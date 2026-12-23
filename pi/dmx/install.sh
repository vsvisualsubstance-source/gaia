#!/bin/bash
# GAIA DMX (base) — script di installazione self-contained
# Uso: cd ~/gaia/dmx && bash install.sh
#
# Modulo "leggero" (system python3 + system paho-mqtt, nessun venv dedicato
# -- stesso principio di pi/mediaplayer/pi/livestream, vedi pi/CLAUDE.md):
# nessuna libreria pesante, l'invio Art-Net è UDP fatto a mano (artnet.py).

set -e
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo ""
echo "╔══════════════════════════════════╗"
echo "║   GAIA DMX (base) — Install      ║"
echo "╚══════════════════════════════════╝"
echo "  Dir: $SCRIPT_DIR"
echo ""

echo "[1/2] Dipendenze Python (paho-mqtt)..."
pip3 install --break-system-packages --quiet paho-mqtt
echo "  ✓ paho-mqtt OK"

# audioop rimosso dalla stdlib in Python 3.13+ (PEP 594) -- serve per il
# livello RMS dell'audio-reattività (_audio_capture_loop in main.py).
# Trovato dal vivo 2026-10-09 su un Pi Python 3.13 (crash immediato,
# ModuleNotFoundError al primo avvio). Backport ufficiale (audioop-lts)
# installato SOLO se manca davvero -- su Python <3.13 l'import nativo
# basta, mai installarlo alla cieca (potrebbe non avere nemmeno una
# wheel compatibile per versioni più vecchie).
if ! python3 -c "import audioop" 2>/dev/null; then
    echo "  audioop non nella stdlib (Python 3.13+) — installo il backport audioop-lts..."
    pip3 install --break-system-packages --quiet audioop-lts
    echo "  ✓ audioop-lts OK"
fi

# Unit generata con l'utente/percorso REALI di questa macchina (MAI un file
# statico con un utente hardcoded -- trovato dal vivo un Pi il cui utente
# reale non era quello presunto, causa di "status=217/USER" in systemd,
# stesso gotcha già documentato in pi/mediaplayer/install.sh).
echo ""
echo "[2/2] Servizio systemd..."
USER_NAME=$(whoami)
USER_UID=$(id -u)
sudo tee /etc/systemd/system/gaia-dmx.service > /dev/null << EOF
[Unit]
Description=GAIA DMX (base) — palette + timeline via Art-Net
After=network-online.target
# Gestito da gaia-agent — NON abilitare con systemctl enable

[Service]
Type=simple
User=$USER_NAME
WorkingDirectory=$SCRIPT_DIR
EnvironmentFile=/etc/gaia/device.conf
EnvironmentFile=-/etc/gaia/dmx.conf
Environment=PYTHONUNBUFFERED=1
# Richiesto dall'audio-reattività (ffmpeg -f alsa): senza questa variabile
# un servizio systemd di sistema non trova la sessione PipeWire
# dell'utente e l'acquisizione fallisce in silenzio (nessun errore
# visibile, solo audio_level fermo a 0) -- stesso identico gotcha già
# documentato/risolto in pi/mediaplayer/pi/livestream.
Environment=XDG_RUNTIME_DIR=/run/user/$USER_UID
ExecStart=/usr/bin/python3 $SCRIPT_DIR/main.py
Restart=on-failure
RestartSec=5
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
EOF
sudo systemctl daemon-reload
echo "  ✓ unit installata per l'utente '$USER_NAME' (NON abilitata/avviata: gestita da gaia-agent)"

# Broker MQTT locale (2026-10-05) -- gaia-dmx e le pagine web locali
# (dmx-touch.html/dmx-editor.html servite da questo Pi, porta 8099)
# parlano SEMPRE con un mosquitto su questa stessa macchina, cosi'
# funzionano anche "in giro" senza rete verso Core (pensato per uso
# touring). Dal 23/12/2026 lo collega agli altri broker di Gaia gaia-mesh
# (gaia_mesh.py, docs/mqtt-distribuito.md: segue l'hub che trova sulla rete,
# Core o touring) al posto del bridge mosquitto fisso verso un indirizzo --
# Admin/Telegram continuano a controllare il device come sempre, zero
# cambi lato Core. Se Core non c'è, il bridge resta semplicemente non
# connesso (ritenta in background), nessun impatto sul funzionamento
# locale. Sempre eseguito, non opzionale: nessuno svantaggio reale per
# un Pi che gira sempre collegato a casa. Autorizzato esplicitamente
# dall'utente (apre un listener websocket sulla rete locale, porta 9001).
echo ""
echo "[3/3] Broker MQTT locale (mosquitto, per funzionare anche senza Core)..."
if ! command -v mosquitto >/dev/null 2>&1; then
    sudo apt-get update -qq
    sudo apt-get install -y -qq mosquitto
fi
sudo systemctl enable mosquitto >/dev/null 2>&1 || true

DMX_CONF=/etc/gaia/dmx.conf
if [ -f "$DMX_CONF" ]; then
    sudo sed -i '/^MQTT_HOST=/d' "$DMX_CONF"
fi
echo "MQTT_HOST=127.0.0.1" | sudo tee -a "$DMX_CONF" > /dev/null

sudo tee /etc/mosquitto/conf.d/gaia-dmx-broker.conf > /dev/null << EOF
# Generato da pi/dmx/install.sh -- broker locale per gaia-dmx e le pagine
# web servite da questo Pi (porta 8099). Vedi config.py per il perché.
listener 1883 127.0.0.1
allow_anonymous true

listener 9001 0.0.0.0
protocol websockets
allow_anonymous true
# collegamento agli altri broker: gaia-mesh.service (niente bridge qui)
EOF
sudo systemctl restart mosquitto
echo "  ✓ broker locale attivo (1883 locale + 9001 websocket)"

# gaia-mesh: mai hub (--no-hub, il broker ascolta solo in locale) e non risponde
# ai DISCOVER dei device; segue l'hub che trova (Core, o il touring in tournee).
# Nome nel mesh = DEVICE_ID dell'agent (pi-<ultimi 6 hex del MAC>, agent/config.py)
MESH_NODE=$(grep -E '^DEVICE_ID=' /etc/gaia/device.conf 2>/dev/null | tail -1 | cut -d= -f2)
if [ -z "$MESH_NODE" ]; then
    for IF in eth0 wlan0; do
        if [ -f /sys/class/net/$IF/address ]; then
            MESH_NODE="pi-$(tr -d ':\n' < /sys/class/net/$IF/address | tail -c 6)"; break
        fi
    done
fi
MESH_NODE="${MESH_NODE:-$(hostname)}"
sudo tee /etc/systemd/system/gaia-mesh.service > /dev/null << EOF
[Unit]
Description=GAIA Mesh (broker locale nel mesh di Gaia, docs/mqtt-distribuito.md)
After=network-online.target mosquitto.service
Wants=network-online.target

[Service]
User=$USER_NAME
WorkingDirectory=$SCRIPT_DIR
Environment=PYTHONUNBUFFERED=1
ExecStart=/usr/bin/python3 $SCRIPT_DIR/gaia_mesh.py --node $MESH_NODE --prio 10 --no-hub --mqtt 127.0.0.1:1883
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF
sudo systemctl daemon-reload
sudo systemctl enable --now gaia-mesh
echo "  ✓ gaia-mesh attivo (segue l'hub di Gaia sulla rete)"

echo ""
echo "╔══════════════════════════════════╗"
echo "║   Installazione completata ✅    ║"
echo "╚══════════════════════════════════╝"
echo ""
echo "  IMPORTANTE: imposta ARTNET_HOST in /etc/gaia/dmx.conf (vedi"
echo "  dmx.conf.example) prima di aspettarti output reale -- senza, il"
echo "  servizio gira (palette/timeline/status funzionano) ma non manda"
echo "  nessun pacchetto Art-Net, solo un avviso nei log."
echo ""
echo "  gaia-dmx è gestito da gaia-agent (start/stop via MQTT o Pi Manager)"
echo "  -- non va abilitato/avviato a mano in produzione."
echo ""
echo "  Avvio manuale per test:"
echo "     sudo systemctl start gaia-dmx"
echo "     journalctl -u gaia-dmx -f"
echo ""
