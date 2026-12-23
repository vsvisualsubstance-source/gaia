#!/usr/bin/env python3
"""
GAIA Agent — daemon di controllo servizi per Raspberry Pi

Responsabilità:
  - Legge device.json all'avvio e porta i servizi allo stato configurato
  - Ascolta comandi MQTT per abilitare/disabilitare/riavviare servizi
  - Pubblica heartbeat ogni HEARTBEAT_INTERVAL secondi
  - Gestisce OTA per aggiornamenti file singoli
  - Auto-rileva periferiche (camera, microfono)
  - Spegnimento programmato opzionale (shutdown_at "HH:MM" in device.json,
    2026-09-19, stesso principio di minipc/installation/agent.py) -- un Pi
    spento così NON ha risveglio remoto, si riaccende solo staccando e
    riattaccando l'alimentazione fisica.
"""
import glob
import hashlib
import json
import os
import re
import signal
import subprocess
import time
import threading
import urllib.request
from datetime import datetime, timezone

import paho.mqtt.client as mqtt
import config
import discovery
import net_resolve


# ──────────────────────────────────────────────────────────────────────
# Stato globale
# ──────────────────────────────────────────────────────────────────────
_running       = True
_device_config = {}
_capabilities  = {}
_config_lock   = threading.Lock()


def _write_file_safe(path: str, content: str):
    """Scrive `content` in `path`, rimuovendolo prima se già esiste --
    questo processo gira come utente normale (vedi pi/CLAUDE.md): se il
    file è rimasto root (scritto a mano/via sudo in passato, es. un test
    manuale), un semplice open(path,"w") fallisce in silenzio con
    PermissionError anche se la DIRECTORY è scrivibile, perché la
    proprietà del file conta più del permesso sulla directory.

    Trovato dal vivo 2026-10-09 su vsrasp01/pi-b2c8db: mediapipe.conf era
    rimasto root da un giro precedente, ogni riavvio di gaia-agent
    crashava su apply_initial_config() -> _write_mediapipe_conf() con
    questo identico errore, in crash-loop per settimane (nessun service
    sopravviveva oltre pochi secondi). Lo stesso schema remove-poi-
    riscrivi era già in uso SOLO in _set_kiosk per kiosk.conf -- qui
    diventa condiviso per ogni file che questo modulo scrive, non solo
    quello. Rimuove l'ambiguità alla radice: dopo questa funzione il
    file è sempre di proprietà di questo processo, qualunque fosse
    prima."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if os.path.exists(path):
        os.remove(path)
    with open(path, "w") as f:
        f.write(content)


def _handle_signal(sig, frame):
    global _running
    _running = False
    print("\n[Agent] Shutdown...")


signal.signal(signal.SIGTERM, _handle_signal)
signal.signal(signal.SIGINT,  _handle_signal)


# ──────────────────────────────────────────────────────────────────────
# device.json
# ──────────────────────────────────────────────────────────────────────
# Default derivati da SERVICE_MAP (che può venire dal manifest per-macchina):
# tutti disabilitati; "camera" esclusa perché è una dipendenza automatica.
_DEFAULT_CONFIG = {
    "device_id": config.DEVICE_ID,
    "stanza":    config.DEFAULT_STANZA,
    "services": {
        k: {"enabled": False} for k in config.SERVICE_MAP if k != "camera"
    },
    # Spegnimento programmato (2026-09-19, stesso principio di
    # minipc/installation/agent.py, portato qui su richiesta esplicita per
    # tutti i Pi): "HH:MM" locale o None = disattivato. ATTENZIONE diversa
    # dalla macchina Windows: un Pi spento via `sudo poweroff` NON ha un
    # equivalente del BIOS RTC wake usato là -- si riaccende SOLO staccando
    # e riattaccando l'alimentazione fisica, stesso limite gia' noto
    # dell'azione "shutdown" diretta via MQTT (vedi pi/CLAUDE.md). Usare con
    # cautela su un Pi non facilmente raggiungibile di persona.
    "shutdown_at": None,
    # Mocap OSC diretto a TouchDesigner (canale 7, pi/mediapipe/README.md) --
    # di default OFF ovunque (comportamento invariato), attivabile da
    # remoto (Pi Manager/MQTT) senza toccare systemd/file a mano. Il
    # servizio 'mediapipe' deve gia' esistere sul device (non ogni Pi ce
    # l'ha) -- vedi _write_mediapipe_conf sotto e set_config.
    "osc_landmarks": False,
}


def load_config() -> dict:
    if os.path.exists(config.DEVICE_JSON):
        with open(config.DEVICE_JSON) as f:
            return json.load(f)
    cfg = _DEFAULT_CONFIG.copy()
    save_config(cfg)
    return cfg


def save_config(cfg: dict):
    cfg["updated"] = datetime.now(timezone.utc).isoformat()
    with _config_lock:
        _write_file_safe(config.DEVICE_JSON, json.dumps(cfg, indent=2))


def _write_device_env(cfg: dict):
    """Scrive /etc/gaia/device.conf — letto dai servizi come EnvironmentFile.

    NON scrive MQTT_HOST (rimosso 2026-09-13): config.MQTT_HOST viene
    mutato a runtime dalla discovery (vedi discovery.discover() in main()),
    che è pensata per essere ri-eseguita ad ogni avvio. Scriverlo qui lo
    persiste come env var in device.conf — al riavvio successivo
    `"MQTT_HOST" not in os.environ` risulta falso e la discovery viene
    SALTATA del tutto, congelando per sempre l'ultimo IP scoperto (anche
    se era solo temporaneo, es. l'IP WiFi di Core durante una demo
    portatile). Bug reale trovato dal vivo su vsrasp01/pi-b2c8db: rimasto
    bloccato 2 giorni a ritentare un IP ormai morto, discovery mai più
    invocata. discovery.py ha già il proprio file di cache
    (gaia_core.json) per "ricorda l'ultimo IP buono" SENZA questo effetto
    collaterale — non serve duplicarlo qui.
    """
    stanza = cfg.get("stanza", config.DEFAULT_STANZA)
    lines = [
        f"CAMERA_NAME={stanza}",
        f"MQTT_PORT={config.MQTT_PORT}",
        f"DEVICE_ID={config.DEVICE_ID}",
    ]
    _write_file_safe(config.DEVICE_ENV_FILE, "\n".join(lines) + "\n")
    print(f"[Agent] device.conf aggiornato → CAMERA_NAME={stanza}")


MEDIAPIPE_CONF_FILE = "/etc/gaia/mediapipe.conf"


def _write_mediapipe_conf(cfg: dict):
    """Scrive /etc/gaia/mediapipe.conf — letto direttamente da
    pi/mediapipe/mediapipe_node.py all'avvio (_load_conf, stesso pattern
    INI di camera.conf), non via systemd EnvironmentFile. Gestisce solo
    OSC_LANDMARKS: se in futuro serve rendere remoto anche OSC_HOST/altri
    campi di quel modulo, aggiungerli qui allo stesso modo. Va chiamata
    PRIMA di un (re)start di 'mediapipe' perché il processo legge questo
    file solo all'avvio, non lo ri-controlla mentre gira.

    PRESERVA le righe non gestite qui (es. MQTT_HOST/MQTT_PORT scritti a
    mano per puntare a un broker diverso da quello di discovery) invece
    di sovrascrivere tutto il file -- trovato dal vivo 2026-10-15 su Pi
    Ingresso: ogni riavvio di gaia-agent (apply_initial_config) chiamava
    questa funzione con un content fisso di una sola riga, cancellando
    silenziosamente un MQTT_HOST impostato a mano poco prima e rompendo
    la connessione MQTT di mediapipe senza nessun errore visibile qui."""
    osc_line = f"OSC_LANDMARKS={'1' if cfg.get('osc_landmarks') else '0'}\n"
    lines = []
    found = False
    if os.path.exists(MEDIAPIPE_CONF_FILE):
        with open(MEDIAPIPE_CONF_FILE) as f:
            for line in f:
                if line.strip().startswith("OSC_LANDMARKS="):
                    lines.append(osc_line)
                    found = True
                else:
                    lines.append(line if line.endswith("\n") else line + "\n")
    if not found:
        lines.append(osc_line)
    _write_file_safe(MEDIAPIPE_CONF_FILE, "".join(lines))
    print(f"[Agent] mediapipe.conf aggiornato → OSC_LANDMARKS={'1' if cfg.get('osc_landmarks') else '0'}")


# ──────────────────────────────────────────────────────────────────────
# Kiosk — switch remoto fra pagine (2026-10-02)
# ──────────────────────────────────────────────────────────────────────
# KIOSK_URL va scritto come stringa GIA' risolta: /etc/gaia/kiosk.conf è
# letto via EnvironmentFile= di systemd, che non fa interpolazione di
# shell -- un ${NODERED_HOST} scritto qui resterebbe letterale, non
# verrebbe mai espanso (il default welcome nel .service invece lo fa
# perché gira dentro `sh -c '...'`). {room} sotto è un vero placeholder
# Python (.format), sostituito subito, non shell.
_KIOSK_CONF = "/etc/gaia/kiosk.conf"
# 'dmx' punta al webserver LOCALE del servizio gaia-dmx (pi/dmx/main.py,
# porta 8099 di convenzione, vedi pi/dmx/config.py TOUCH_PORT) invece che
# a OPS/Node-RED -- stesso contenuto (www/ e' una copia di web/
# dmx-touch.html), ma senza dipendere da OPS per il semplice HTML/JS. Resta
# comunque una dipendenza reale dal broker MQTT di Core per il controllo.
KIOSK_PAGES = {
    "dmx": "http://localhost:8099/dmx-touch.html?room={room}",
}


def _set_kiosk(page: str, room: str = None) -> bool:
    """page='welcome' ripristina il default del service file (nessun
    KIOSK_URL in kiosk.conf); un'altra chiave in KIOSK_PAGES punta invece
    al proprio URL (template con {room})."""
    room = room or _device_config.get("stanza", config.DEFAULT_STANZA)
    if page == "welcome":
        content = ""
    elif page in KIOSK_PAGES:
        content = f"KIOSK_URL={KIOSK_PAGES[page].format(room=room)}\n"
    else:
        print(f"[Agent] set_kiosk: pagina sconosciuta {page!r} (valide: welcome, {', '.join(KIOSK_PAGES)})")
        return False
    try:
        _write_file_safe(_KIOSK_CONF, content)
    except OSError as e:
        print(f"[Agent] set_kiosk: impossibile scrivere {_KIOSK_CONF}: {e}")
        return False
    with _config_lock:
        _device_config.setdefault("services", {}).setdefault("kiosk", {})["enabled"] = True
        _device_config["kiosk_page"] = page
    save_config(_device_config)
    enable_service("kiosk", _device_config)   # avvia se non già attivo (gestisce anche il Conflicts= con screen)
    restart_service("kiosk")                  # forza la rilettura del nuovo KIOSK_URL anche se era già attivo
    print(f"[Agent] Kiosk → {page}" + (f" ({content.strip()})" if content else " (default welcome)"))
    return True


# ──────────────────────────────────────────────────────────────────────
# Capability detection
# ──────────────────────────────────────────────────────────────────────


def _service_endpoints(key: str, stanza: str, ip: str) -> dict:
    """Dove consumare ogni servizio — la parte 'semantica' del profilo
    (docs/gaia-semantico.md, contratto 1). Chi legge il profilo scopre gli
    endpoint senza hardcodare IP o topic."""
    if key == "camera":
        return {"mjpeg": f"http://{ip}:8766/video"}
    if key == "voice":
        return {"tts": f"gaia/voice/tts/{stanza}",
                "command": f"gaia/voice/command/{stanza}",
                "stats": f"gaia/voice/stats/{stanza}"}
    if key == "mediapipe":
        return {"pose": "gaia/mediapipe/pose"}
    if key == "mediaplayer":
        return {"command": f"gaia/media/{stanza}/command",
                "status": f"gaia/media/{stanza}/status"}
    if key == "herbarium":
        return {"note": f"gaia/herbarium/{stanza}/note",
                "state": f"gaia/herbarium/{stanza}/state"}
    if key == "yolo":
        return {"frame": f"gaia/{stanza}/frame",
                "snapshot": f"gaia/{stanza}/snapshot"}
    if key == "livestream":
        return {"stream": f"http://{ip}:8000/stream.ogg",
                "command": f"gaia/livestream/{stanza}/command",
                "state": f"gaia/livestream/{stanza}/state"}
    return {}


def detect_capabilities() -> dict:
    caps = {}
    caps["camera"] = len(glob.glob("/dev/video*")) > 0
    caps["mic"] = False
    try:
        r = subprocess.run(["arecord", "-l"], capture_output=True, text=True, timeout=5)
        caps["mic"] = "card" in r.stdout
    except Exception:
        pass
    # F4 gaia-semantico: capability estese → il Core suggerisce i moduli
    caps["audio_out"] = False
    try:
        # LANG=C: con locale italiana aplay scrive "scheda 0:" e il match
        # "card" falliva — il minipc risultava senza audio pur avendo la ALC3234
        r = subprocess.run(["aplay", "-l"], capture_output=True, text=True, timeout=5,
                           env={**os.environ, "LANG": "C"})
        caps["audio_out"] = "card" in r.stdout
    except Exception:
        pass
    caps["display"] = False
    try:
        for st in glob.glob("/sys/class/drm/*/status"):
            if open(st).read().strip() == "connected":
                caps["display"] = True
                break
    except Exception:
        pass
    caps["midi"] = sorted(os.path.basename(p) for p in glob.glob("/dev/snd/midi*") + glob.glob("/dev/midi*"))
    caps["i2c"] = len(glob.glob("/dev/i2c-*")) > 0
    return caps


# ──────────────────────────────────────────────────────────────────────
# Service management
# ──────────────────────────────────────────────────────────────────────
def _systemctl(action: str, unit: str) -> bool:
    try:
        r = subprocess.run(
            ["sudo", "systemctl", action, unit],
            capture_output=True, timeout=15
        )
        ok = r.returncode == 0
        print(f"[Agent] systemctl {action} {unit} → {'OK' if ok else 'FAIL'}")
        return ok
    except Exception as e:
        print(f"[Agent] systemctl error: {e}")
        return False


def service_status(key: str) -> str:
    unit = config.SERVICE_MAP.get(key)
    if not unit:
        return "unknown"
    try:
        r = subprocess.run(
            ["systemctl", "is-active", unit],
            capture_output=True, text=True, timeout=5
        )
        return r.stdout.strip()   # "active" | "inactive" | "failed"
    except Exception:
        return "unknown"


def all_statuses() -> dict:
    return {k: service_status(k) for k in config.SERVICE_MAP}


# Servizi che richiedono un ALTRO servizio attivo per funzionare — avviato
# automaticamente insieme (herbmp legge gaia/mediapipe/pose: senza mediapipe
# resta sordo). NON disabilitato automaticamente quando il richiedente si
# spegne: mediapipe può servire ad altro (RPG, game.html) anche da solo.
# herbsim/herbmp sono solo generatori di note finte (plant_simulator.py /
# mediapipe_source.py) — è gaia-herbarium.service (main.py) il motore che le
# ascolta e le suona via Carla. Senza di lui attivo, silenzio totale anche a
# simulatore acceso (bug dal vivo 2026-08-13 su vsrasp01: "non sento
# herbarium suonare se attivo il simulatore" — herbsim/herbmp mancavano
# della dipendenza su "herbarium" stesso, solo herbmp→mediapipe era dichiarata).
#
# camera: fino a v1.0.1 era un servizio a sé, poi resa una dipendenza
# ref-counted "silenziosa" (CAMERA_CONSUMERS/_sync_camera, mai accendibile/
# spegnibile a mano, si fermava da sola appena l'ultimo consumer si
# spegneva) — rotto il caso d'uso "camera accesa da sola per servire
# web/cameras.html senza yolo/mediapipe attivi" che il primo Pi (ingresso)
# supportava. Segnalato dal vivo 2026-08-14. Tornata un servizio normale,
# qui sotto come dipendenza di yolo/mediapipe/kiosk con lo stesso principio
# di herbmp: si accende da sola quando serve, non si spegne da sola quando
# il richiedente si spegne — va spenta esplicitamente se non serve più.
SERVICE_DEPENDENCIES = {
    "herbmp":     ("mediapipe", "herbarium"),
    "herbsim":    ("herbarium",),
    "yolo":       ("camera",),
    "mediapipe":  ("camera",),
    "kiosk":      ("camera",),   # bolla MJPEG della welcome (localhost:8766)
}


def _sync_dependencies(key: str, cfg: dict):
    """Avvia (se non già attivi) i servizi da cui 'key' dipende e li marca
    enabled in cfg — idempotente."""
    for dep in SERVICE_DEPENDENCIES.get(key, ()):
        if dep not in config.SERVICE_MAP:
            continue
        cfg.setdefault("services", {}).setdefault(dep, {})["enabled"] = True
        if service_status(dep) != "active":
            print(f"[Agent] Avvio {dep} (richiesto da {key})")
            _systemctl("start", config.SERVICE_MAP[dep])
            time.sleep(1)


# ──────────────────────────────────────────────────────────────────────
# Profilo eth0 — DMX (Art-Net) vs normale (DHCP), 2026-10-02
# ──────────────────────────────────────────────────────────────────────
# Trovato dal vivo su Pi Ingresso: la rete Art-Net del DMX non ha DHCP
# (comune per reti di illuminazione professionali), serve un IP statico
# su eth0 -- ma SOLO mentre il servizio dmx è davvero attivo. Lasciare
# l'IP statico anche a dmx spento intrappolerebbe chiunque ricolleghi
# quella porta a una LAN normale (nessun indirizzo valido lì, DHCP mai
# provato). L'indirizzo è per-Pi (reti Art-Net diverse hanno subnet
# diverse, e due Pi sulla STESSA rete non possono avere lo stesso IP
# statico) -- letto da /etc/gaia/dmx.conf (DMX_ETH_ADDRESS), MAI
# indovinato: senza quella riga enable_service('dmx') parte comunque ma
# non tocca la rete, stesso principio già seguito per ARTNET_HOST in
# pi/dmx/config.py.
def _dmx_conf_value(key: str) -> str:
    path = "/etc/gaia/dmx.conf"
    if not os.path.exists(path):
        return ""
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line.startswith(f"{key}="):
                return line.split("=", 1)[1].strip()
    return ""


def _dmx_eth_address() -> str:
    return _dmx_conf_value("DMX_ETH_ADDRESS")


def _eth_connection_name() -> str:
    """Nome della connessione NetworkManager della porta Ethernet da usare
    per il DMX. Se DMX_ETH_IFACE è impostato in dmx.conf (es. 'eth1' --
    un secondo NIC USB dedicato, trovato dal vivo 2026-10-15 su Pi
    Ingresso), cerca ESATTAMENTE quel device: con due porte Ethernet
    (eth0 LAN normale + eth1 DMX) scegliere "la prima 802-3-ethernet
    trovata" da nmcli è un indovinello che potrebbe anche azzeccare eth0
    e metterlo offline mentre DMX è attivo -- mai indovinato, stesso
    principio di DMX_ETH_ADDRESS. Senza DMX_ETH_IFACE (Pi con un solo
    NIC, comportamento storico), torna alla prima Ethernet trovata.

    Il campo DEVICE di `nmcli connection show` (senza --active) è vuoto
    per un profilo non attualmente attivo -- trovato dal vivo: la rete
    Art-Net non ha DHCP, NetworkManager lascia il device 'disconnesso'
    dopo il tentativo automatico fallito, quindi filtrare su quel campo
    fallisce proprio quando serve (DMX appena acceso). Il campo statico
    `connection.interface-name` del profilo invece resta sempre pinnato
    al device, attivo o no -- una query extra per candidato, ma affidabile."""
    iface = _dmx_conf_value("DMX_ETH_IFACE")
    try:
        r = subprocess.run(["nmcli", "-t", "-f", "NAME,TYPE", "connection", "show"],
                            capture_output=True, text=True, timeout=10)
        candidates = []
        for line in r.stdout.splitlines():
            if ":" not in line:
                continue
            name, ctype = line.rsplit(":", 1)
            if ctype == "802-3-ethernet":
                candidates.append(name)
        if not iface:
            return candidates[0] if candidates else ""
        for name in candidates:
            rr = subprocess.run(["nmcli", "-t", "-f", "connection.interface-name", "connection", "show", name],
                                 capture_output=True, text=True, timeout=10)
            if rr.stdout.strip().split(":", 1)[-1] == iface:
                return name
        print(f"[Agent] _eth_connection_name: DMX_ETH_IFACE={iface!r} non trovato tra le connessioni Ethernet")
    except Exception as e:
        print(f"[Agent] _eth_connection_name: errore ({e})")
    return ""


def _set_eth_profile(mode: str, force: bool = False):
    """mode='dmx' -> IP statico (no default route, mai in competizione col
    WiFi); mode='normal' -> DHCP, comportamento di sempre. No-op silenzioso
    se non c'è una connessione Ethernet (Pi senza eth0 collegato) o se
    DMX_ETH_ADDRESS non è configurato (vedi sopra).

    Interamente avvolta in try/except, apposta: trovato dal vivo che
    `nmcli connection up` su una rete SENZA DHCP (tipico di una rete
    Art-Net, vedi sopra) resta appesa fino al proprio timeout interno
    aspettando una lease che non arriverà mai -- superava il timeout di
    subprocess qui sotto e l'eccezione (TimeoutExpired, non gestita)
    uccideva l'intero thread di _handle_command PRIMA che arrivasse a
    fermare/avviare il servizio vero. `-w 5` (wait) limita quanto nmcli
    stesso aspetta prima di restituire il controllo comunque -- la
    riconfigurazione di rete non deve MAI poter bloccare l'azione sul
    servizio, che conta di più."""
    try:
        name = _eth_connection_name()
        if not name:
            return
        # DMX_ETH_RESERVED=1 (18/12/2026, Pi Ingresso): la porta e' solo per il DMX,
        # resta sull'IP Art-Net (never-default) anche a servizio spento -- tornando a
        # DHCP aveva preso il gateway dal DHCP della rete show e tolto la LAN al WiFi.
        # force=True solo per liberare una porta che smette di essere quella DMX.
        if mode != "dmx" and not force and _dmx_conf_value("DMX_ETH_RESERVED").lower() in ("1", "yes", "true"):
            mode = "dmx"
        if mode == "dmx":
            addr = _dmx_eth_address()
            if not addr:
                print("[Agent] DMX_ETH_ADDRESS non impostato in /etc/gaia/dmx.conf, profilo eth invariato")
                return
            args = ["ipv4.method", "manual", "ipv4.addresses", addr,
                    "ipv4.gateway", "", "ipv4.never-default", "yes"]
        else:
            args = ["ipv4.method", "auto", "ipv4.addresses", "", "ipv4.never-default", "no"]
        subprocess.run(["sudo", "nmcli", "connection", "modify", name] + args,
                        capture_output=True, timeout=10)
        subprocess.run(["sudo", "nmcli", "-w", "5", "connection", "down", name],
                        capture_output=True, timeout=10)
        ok = subprocess.run(["sudo", "nmcli", "-w", "5", "connection", "up", name],
                             capture_output=True, timeout=10).returncode == 0
        print(f"[Agent] Profilo eth '{name}' → {mode} ({'OK' if ok else 'parziale (normale senza DHCP sulla rete DMX)'})")
    except Exception as e:
        print(f"[Agent] _set_eth_profile({mode!r}): errore non bloccante ({e})")


def enable_service(key: str, cfg: dict = None) -> bool:
    if cfg is not None:
        _sync_dependencies(key, cfg)
    if key == "dmx":
        _set_eth_profile("dmx")
    unit = config.SERVICE_MAP.get(key)
    if not unit:
        return False
    return _systemctl("start", unit)


def disable_service(key: str, cfg: dict = None) -> bool:
    if key == "dmx":
        _set_eth_profile("normal")
    unit = config.SERVICE_MAP.get(key)
    if not unit:
        return False
    return _systemctl("stop", unit)


def restart_service(key: str) -> bool:
    unit = config.SERVICE_MAP.get(key)
    if not unit:
        return False
    return _systemctl("restart", unit)


# ──────────────────────────────────────────────────────────────────────
# MQTT
# ──────────────────────────────────────────────────────────────────────
_mqtt = mqtt.Client(client_id=f"gaia-agent-{config.DEVICE_ID}")
_mqtt.reconnect_delay_set(min_delay=2, max_delay=30)

# Ri-scoperta automatica dopo disconnessione prolungata (2026-09-19, bug
# reale trovato due volte dal vivo — Corridoio e installation-silver-filoq:
# discovery.discover() gira UNA SOLA VOLTA all'avvio del processo; se la
# rete cambia sotto il processo già vivo (Pi spostato di rete, o la prima
# scelta si rivela irraggiungibile solo al connect vero, es. dopo un
# riavvio reale), paho continua a ritentare lo STESSO host morto in eterno
# col solo backoff di reconnect_delay_set, mai una nuova discovery — unico
# modo per uscirne era riavviare l'agent a mano. Qui: se resta disconnesso
# più di RECOVERY_THRESHOLD secondi, il loop principale (main(), già gira
# ogni 1s) ri-esegue la discovery e ripunta il client su un host nuovo se
# diverso da quello attuale.
_mqtt_connected = False
_last_disconnect_ts = time.time()
_next_rediscovery_ts = 0
RECOVERY_THRESHOLD = 90


def _on_connect(client, userdata, flags, rc, properties=None):
    global _mqtt_connected
    if rc == 0:
        _mqtt_connected = True
        client.subscribe(f"gaia/device/{config.DEVICE_ID}/command")
        client.subscribe("gaia/device/all/command")
        print(f"[MQTT] Connesso — device_id: {config.DEVICE_ID}")
        _publish_status()
    else:
        print(f"[MQTT] Connessione fallita rc={rc}")


def _on_disconnect(client, userdata, rc, properties=None):
    global _mqtt_connected, _last_disconnect_ts
    was_connected = _mqtt_connected
    _mqtt_connected = False
    if was_connected:
        _last_disconnect_ts = time.time()
    if rc != 0:
        print(f"[MQTT] Disconnesso (rc={rc})")


def _maybe_rediscover():
    """Chiamata ad ogni giro del loop principale — vedi commento sopra
    _mqtt_connected. No-op quasi sempre (early return), costo trascurabile."""
    global _next_rediscovery_ts
    if _mqtt_connected:
        return
    now = time.time()
    if now - _last_disconnect_ts < RECOVERY_THRESHOLD or now < _next_rediscovery_ts:
        return
    _next_rediscovery_ts = now + RECOVERY_THRESHOLD
    print(f"[Agent] Disconnesso da oltre {RECOVERY_THRESHOLD}s, ri-eseguo discovery...")
    try:
        info = discovery.discover(cached_host=config.MQTT_HOST)
    except Exception as e:
        print(f"[Agent] Ri-discovery fallita: {e}")
        return
    if info and info.get("mqtt_host") and info["mqtt_host"] != config.MQTT_HOST:
        print(f"[Agent] Nuovo host trovato: {info['mqtt_host']} (era {config.MQTT_HOST})")
        config.MQTT_HOST = info["mqtt_host"]
        config.MQTT_PORT = int(info.get("mqtt_port", config.MQTT_PORT))
        try:
            _mqtt.connect_async(config.MQTT_HOST, config.MQTT_PORT, 60)
        except Exception as e:
            print(f"[Agent] connect_async fallita: {e}")
    else:
        print("[Agent] Ri-discovery: nessun host migliore trovato, continuo a ritentare quello attuale")


def _on_message(client, userdata, msg):
    try:
        cmd = json.loads(msg.payload)
        threading.Thread(target=_handle_command, args=(cmd,), daemon=True).start()
    except Exception as e:
        print(f"[MQTT] Errore parsing comando: {e}")


_mqtt.on_connect    = _on_connect
_mqtt.on_disconnect = _on_disconnect
_mqtt.on_message    = _on_message


def _publish_status():
    payload = {
        "device_id":    config.DEVICE_ID,
        "name":         _device_config.get("name", _device_config.get("stanza", config.DEFAULT_STANZA)),
        "stanza":       _device_config.get("stanza", config.DEFAULT_STANZA),
        "role":         config.MACHINE_ROLE,
        "ip":           _get_ip(),
        "tailscale_ip": net_resolve.local_tailscale_ip(),
        "internet":     net_resolve.has_internet(),
        "capabilities": _capabilities,
        "services":     all_statuses(),
        "config":       _device_config.get("services", {}),
        "shutdown_at":  _device_config.get("shutdown_at"),
        "osc_landmarks": _device_config.get("osc_landmarks", False),
        "kiosk_page":   _device_config.get("kiosk_page", "welcome"),
        "uptime":       _get_uptime(),
        "ts":           int(time.time() * 1000),
    }
    _mqtt.publish(
        f"gaia/device/{config.DEVICE_ID}/status",
        json.dumps(payload),
        retain=True
    )
    _publish_profile(payload)


def _publish_profile(status_payload: dict):
    """Profilo semantico retained (docs/gaia-semantico.md): capability +
    servizi CON endpoint. Consumato da registry, cameras.html, scene worker."""
    stanza = status_payload.get("stanza", "")
    ip     = status_payload.get("ip", "")
    services = {}
    for key in config.SERVICE_MAP:
        services[key] = {
            "state": service_status(key),
            "endpoints": _service_endpoints(key, stanza, ip),
        }
    profile = {
        "device_id":    config.DEVICE_ID,
        "role":         config.MACHINE_ROLE,
        "room":         stanza,
        "ip":           ip,
        "tailscale_ip": status_payload.get("tailscale_ip"),
        "internet":     status_payload.get("internet"),
        "capabilities": status_payload.get("capabilities", {}),
        "services":     services,
        "sw_version":   config.SW_VERSION,
        "ts":           int(time.time() * 1000),
    }
    _mqtt.publish(f"gaia/devices/{config.DEVICE_ID}/profile",
                  json.dumps(profile), retain=True)


def _notify_telegram(text: str):
    """Stesso topic/pattern di minipc/installation/agent.py — un publish su
    gaia/notify/telegram, consumato dal dispatcher Telegram esistente. Qui
    ancora più importante che su una macchina Windows: un Pi spento non ha
    un risveglio remoto, l'unico avviso possibile è PRIMA che succeda."""
    try:
        _mqtt.publish("gaia/notify/telegram", json.dumps({"text": text}))
    except Exception as e:
        print(f"[Agent] Errore notifica Telegram: {e}")


def _clock_synced() -> bool:
    """True solo se l'orologio di sistema è stato davvero sincronizzato
    via NTP. Un Raspberry Pi non ha RTC: all'avvio l'ora parte da quella
    salvata da fake-hwclock (tipicamente vicina all'ultimo spegnimento,
    MAI quella vera) finché la rete non sincronizza — può volerci da
    pochi secondi a parecchio, a seconda di quanto è lenta ad alzarsi.

    Bug reale trovato dal vivo 2026-10-09 su un Pi appena clonato dalla
    golden card: ereditava lo stesso `shutdown_at` ("02:0X") degli altri
    Pi, e l'ora stantia di fake-hwclock combaciava per puro caso con
    quel valore ad OGNI singolo boot, ben prima che NTP avesse la
    possibilità di correggerla — il controllo sotto (prima di questo
    fix) si fidava ciecamente di datetime.now() e spegneva il Pi quasi
    subito dopo l'avvio. Sembrava un guasto hardware (si vedeva solo lo
    schermo spegnersi su "plymouth poweroff"), non un bug software —
    niente nei log suggeriva uno shutdown programmato finché non si è
    guardato il boot dal vivo con un monitor."""
    try:
        r = subprocess.run(["timedatectl", "show", "-p", "NTPSynchronized", "--value"],
                            capture_output=True, text=True, timeout=3)
        return r.stdout.strip() == "yes"
    except Exception:
        return False   # non si sa -> non fidarsi, meglio saltare un giro che spegnere per errore


def _do_shutdown(reason: str):
    """Unico punto che spegne davvero il Pi -- usato sia dal comando MQTT
    diretto sia dal trigger programmato (vedi main(), shutdown_at) cosi' i
    due percorsi restano coerenti, stesso schema di minipc/installation/."""
    print(f"[Agent] Shutdown ({reason}) — eseguo tra 2s.")
    _notify_telegram(
        f"🔌 Shutdown ({reason}) sul Pi \"{_device_config.get('stanza','?')}\" — "
        "in corso. Si riaccende SOLO staccando/riattaccando l'alimentazione."
    )
    _publish_status()
    time.sleep(2)
    subprocess.run(["sudo", "poweroff"])


def _get_ip() -> str:
    """IP della rotta di DEFAULT, non il primo di `hostname -I` -- quello
    può restituire un'interfaccia isolata come eth0 in modalità Art-Net
    del DMX (bug reale trovato dal vivo 2026-10-13: Admin mostrava
    l'IP 2.1.1.x del DMX invece del vero IP WiFi/LAN del Pi, irraggiungibile
    da dove serve davvero per trovarlo/configurarlo). `ip route get` legge
    solo la tabella di routing (nessun pacchetto mandato davvero) e
    restituisce la src IP che si userebbe per uscire -- coerente con
    `ipv4.never-default` già usato per tenere eth0 fuori dalla rotta
    predefinita quando il DMX è attivo (vedi _set_eth_profile)."""
    try:
        r = subprocess.run(["ip", "-4", "route", "get", "1.1.1.1"],
                            capture_output=True, text=True, timeout=3)
        m = re.search(r"\bsrc (\d+\.\d+\.\d+\.\d+)", r.stdout)
        if m:
            return m.group(1)
    except Exception:
        pass
    try:
        r = subprocess.run(["hostname", "-I"], capture_output=True, text=True, timeout=3)
        return r.stdout.strip().split()[0]
    except Exception:
        return "?"


def _get_uptime() -> int:
    try:
        with open("/proc/uptime") as f:
            return int(float(f.read().split()[0]))
    except Exception:
        return 0


# ──────────────────────────────────────────────────────────────────────
# Command handler
# ──────────────────────────────────────────────────────────────────────
def _handle_command(cmd: dict):
    action  = cmd.get("action", "")
    service = cmd.get("service", "")

    print(f"[Agent] Comando ricevuto: {cmd}")

    if action == "enable" and service:
        with _config_lock:
            _device_config.setdefault("services", {}).setdefault(service, {})["enabled"] = True
        ok = enable_service(service, _device_config)
        if ok:
            save_config(_device_config)
        else:
            with _config_lock:
                _device_config["services"][service]["enabled"] = False

    elif action == "disable" and service:
        with _config_lock:
            _device_config.setdefault("services", {}).setdefault(service, {})["enabled"] = False
        ok = disable_service(service, _device_config)
        if ok:
            save_config(_device_config)
        else:
            with _config_lock:
                _device_config["services"][service]["enabled"] = True

    elif action == "restart" and service:
        restart_service(service)

    elif action == "set_config":
        stanza_changed = False
        with _config_lock:
            if "stanza" in cmd:
                if cmd["stanza"] != _device_config.get("stanza"):
                    _device_config["stanza"] = cmd["stanza"]
                    stanza_changed = True
            if "name" in cmd:
                _device_config["name"] = cmd["name"]
            if "shutdown_at" in cmd:
                val = cmd["shutdown_at"]
                if val in (None, ""):
                    _device_config["shutdown_at"] = None
                elif isinstance(val, str) and re.fullmatch(r"([01]\d|2[0-3]):[0-5]\d", val):
                    _device_config["shutdown_at"] = val
                else:
                    print(f"[Agent] shutdown_at non valido (atteso HH:MM o null): {val!r}, ignorato")
            if "osc_landmarks" in cmd:
                osc_landmarks_changed = bool(cmd["osc_landmarks"]) != _device_config.get("osc_landmarks", False)
                _device_config["osc_landmarks"] = bool(cmd["osc_landmarks"])
            else:
                osc_landmarks_changed = False
            if "services" in cmd:
                for svc, val in cmd["services"].items():
                    enabled = val if isinstance(val, bool) else val.get("enabled", False)
                    _device_config.setdefault("services", {}).setdefault(svc, {})["enabled"] = enabled
                    if enabled:
                        enable_service(svc, _device_config)
                    else:
                        disable_service(svc, _device_config)
        save_config(_device_config)
        _write_device_env(_device_config)
        if stanza_changed:
            # Riavvia i servizi attivi so che leggano il nuovo CAMERA_NAME
            for svc, cfg in _device_config.get("services", {}).items():
                if cfg.get("enabled") and service_status(svc) == "active":
                    print(f"[Agent] Riavvio {svc} per cambio stanza")
                    restart_service(svc)
        if osc_landmarks_changed:
            _write_mediapipe_conf(_device_config)
            # mediapipe_node.py legge mediapipe.conf solo all'avvio -- se
            # e' gia' acceso va riavviato per applicare il nuovo valore.
            # Se il device non ha nemmeno il servizio 'mediapipe' (non
            # tutti i Pi ce l'hanno), service_status ritorna "unknown" e
            # qui non facciamo nulla -- il file resta scritto per quando
            # (se mai) quel servizio verra' aggiunto.
            if service_status("mediapipe") == "active":
                print(f"[Agent] Riavvio mediapipe per applicare osc_landmarks={_device_config['osc_landmarks']}")
                restart_service("mediapipe")

    elif action == "set_kiosk":
        _set_kiosk(cmd.get("page", ""), cmd.get("room"))

    elif action == "status":
        pass   # risponde sotto con _publish_status()

    elif action == "reboot":
        _publish_status()
        time.sleep(2)
        subprocess.run(["sudo", "reboot"])
        return

    elif action == "shutdown":
        _do_shutdown("richiesto da remoto")
        return

    elif action == "ota_update":
        threading.Thread(
            target=_ota_update,
            args=(cmd.get("service", ""), cmd.get("url", ""), cmd.get("md5", ""),
                  cmd.get("filename", ""), cmd.get("version", "?")),
            daemon=True
        ).start()
        return   # status verrà pubblicato al termine dell'OTA

    else:
        print(f"[Agent] Azione non riconosciuta: {action}")

    _publish_status()


# ──────────────────────────────────────────────────────────────────────
# OTA — aggiornamento file singolo
# ──────────────────────────────────────────────────────────────────────
def _ota_ack(status: str, version: str, error: str = None):
    payload = {
        "device_id": config.DEVICE_ID,
        "type":      "agent",
        "status":    status,
        "version":   version,
        "ts":        int(time.time() * 1000),
    }
    if error:
        payload["error"] = error
    _mqtt.publish(f"gaia/devices/{config.DEVICE_ID}/ota/ack", json.dumps(payload), retain=False)


def _ota_update(service_key: str, url: str, md5_expected: str, filename: str, version: str = "?"):
    target_dir = config.SERVICE_DIRS.get(service_key)
    if not target_dir or not url:
        print("[OTA] Parametri mancanti")
        _ota_ack("failed", version, "missing_params")
        return

    fname = filename or url.split("/")[-1]
    target_real = os.path.realpath(target_dir)
    dest = os.path.realpath(os.path.join(target_dir, fname))
    if not dest.startswith(target_real + os.sep):
        print(f"[OTA] Path traversal: {fname}")
        _ota_ack("failed", version, "path_traversal")
        return
    tmp = dest + ".ota_tmp"

    print(f"[OTA] Download {url} → {dest}")
    try:
        urllib.request.urlretrieve(url, tmp)

        if md5_expected:
            with open(tmp, "rb") as f:
                actual = hashlib.md5(f.read()).hexdigest()
            if actual != md5_expected:
                print(f"[OTA] MD5 mismatch: {actual} != {md5_expected}")
                os.remove(tmp)
                _ota_ack("failed", version, "md5_mismatch")
                return

        os.replace(tmp, dest)
        print(f"[OTA] ✓ Aggiornato: {dest}")

        # Riavvia il servizio aggiornato
        restart_service(service_key)
        _ota_ack("updated", version)

    except Exception as e:
        print(f"[OTA] Errore: {e}")
        if os.path.exists(tmp):
            os.remove(tmp)
        _ota_ack("failed", version, str(e))

    _publish_status()


# ──────────────────────────────────────────────────────────────────────
# Avvio iniziale — porta i servizi allo stato in device.json
# ──────────────────────────────────────────────────────────────────────
def apply_initial_config():
    _write_device_env(_device_config)   # assicura /etc/gaia/device.conf aggiornato
    _write_mediapipe_conf(_device_config)   # idem per mediapipe.conf (osc_landmarks) --
    # PRIMA del loop sotto: se mediapipe e' enabled, deve gia' trovare il
    # file giusto al suo primo avvio, non solo dopo un set_config successivo.
    # camera è un servizio normale ora (vedi SERVICE_DEPENDENCIES sopra): se è
    # enabled per conto suo, o se lo è yolo/mediapipe/kiosk (che la richiedono
    # come dipendenza), parte comunque in questo stesso giro — enable_service
    # è idempotente, non serve più avviarla qui a parte prima del loop.
    for svc, cfg in _device_config.get("services", {}).items():
        if cfg.get("enabled", False):
            print(f"[Agent] Avvio: {svc}")
            enable_service(svc, _device_config)
        else:
            disable_service(svc, _device_config)


# ──────────────────────────────────────────────────────────────────────
# Provision — registrazione presso Gaia Core (livello 3, best effort)
# ──────────────────────────────────────────────────────────────────────
def _hw_model() -> str:
    try:
        with open("/proc/device-tree/model") as f:
            return f.read().strip("\x00").strip()
    except OSError:
        return os.uname().machine


def _provision_register() -> str | None:
    """POST /api/provision su gaia_admin. Ritorna la stanza assegnata o None.

    Best effort: qualsiasi errore lascia la config locale invariata —
    il Pi resta pienamente funzionante anche senza Gaia Core aggiornato.
    Contratto: docs/discovery-protocol.md
    """
    admin_port = 8765
    try:
        with open(discovery.CACHE_FILE) as f:
            admin_port = int(json.load(f).get("admin_port", 8765))
    except (OSError, ValueError):
        pass
    try:
        payload = json.dumps({
            "device_id":    config.DEVICE_ID,
            "mac":          config.MAC,
            "hw":           _hw_model(),
            "sw_version":   config.SW_VERSION,
            "stanza":       _device_config.get("stanza"),
            "capabilities": _capabilities,
        }).encode()
        req = urllib.request.Request(
            f"http://{config.MQTT_HOST}:{admin_port}/api/provision",
            data=payload, headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=5) as r:
            resp = json.load(r)
        if resp.get("assigned") and resp.get("stanza"):
            return resp["stanza"]
        print("[Agent] Provision OK — nessuna stanza assegnata centralmente")
    except Exception as e:
        print(f"[Agent] Provision non riuscito (ignoro): {e}")
    return None


# ──────────────────────────────────────────────────────────────────────
# Main
# ──────────────────────────────────────────────────────────────────────
def main():
    global _device_config, _capabilities

    _device_config = load_config()
    _capabilities  = detect_capabilities()

    # Aggiorna device_id nel file se era quello di default
    if _device_config.get("device_id") in ("pi-CONFIGURA", "pi-unknown"):
        _device_config["device_id"] = config.DEVICE_ID
        save_config(_device_config)

    # Discovery di Gaia Core (cache → beacon UDP broadcast → mDNS).
    # Un MQTT_HOST esplicito da env mantiene la priorità (layering config);
    # GAIA_DISCOVERY=0 disattiva del tutto la ricerca.
    # 19/12/2026: UN solo giro di discovery all'avvio, poi si parte comunque con la
    # config locale (device.json). Prima il loop bloccava finche' Core non
    # rispondeva: con Core spento il Pi restava minuti senza kiosk ne' camera
    # (schermo nero, sembrava in crash). Il Pi deve funzionare da solo; Core lo
    # ritrova in background _maybe_rediscover (ogni RECOVERY_THRESHOLD s).
    found = None
    if "MQTT_HOST" not in os.environ and os.getenv("GAIA_DISCOVERY", "1") != "0":
        try:
            found = discovery.discover(cached_host=config.MQTT_HOST)
        except Exception as e:
            print(f"[Agent] discovery all'avvio fallita: {e}")
        if found:
            if found["mqtt_host"] != config.MQTT_HOST:
                print(f"[Agent] Gaia Core trovato: {found['mqtt_host']} (config era {config.MQTT_HOST})")
            config.MQTT_HOST = found["mqtt_host"]
            config.MQTT_PORT = int(found.get("mqtt_port", config.MQTT_PORT))
        else:
            print("[Agent] Gaia Core non trovato: parto da solo con la config locale, lo cerco in background")

    # Registrazione presso Gaia Core: se l'admin ha assegnato una stanza
    # diversa, vince quella centrale (prima di scrivere device.conf).
    # Solo se Core c'e': senza, sarebbe solo un timeout in piu' prima dei servizi.
    assigned = _provision_register() if (found or "MQTT_HOST" in os.environ) else None
    if assigned and assigned != _device_config.get("stanza"):
        print(f"[Agent] Stanza assegnata da Gaia Core: {assigned}")
        _device_config["stanza"] = assigned
        save_config(_device_config)

    print(f"[GAIA Agent] device_id : {config.DEVICE_ID}")
    print(f"[GAIA Agent] stanza    : {_device_config.get('stanza')}")
    print(f"[GAIA Agent] camera    : {_capabilities.get('camera')}")
    print(f"[GAIA Agent] mic       : {_capabilities.get('mic')}")
    print(f"[GAIA Agent] MQTT      : {config.MQTT_HOST}:{config.MQTT_PORT}")

    apply_initial_config()

    # connect_async: mai un'eccezione qui se il broker non c'e' (prima: crash
    # e restart a ripetizione dell'agent). paho ritenta da solo
    # (reconnect_delay_set), _maybe_rediscover cerca un host migliore.
    _mqtt.connect_async(config.MQTT_HOST, config.MQTT_PORT, 60)
    _mqtt.loop_start()

    last_heartbeat = 0
    last_scheduled_shutdown_date = None
    while _running:
        now = time.time()
        if now - last_heartbeat >= config.HEARTBEAT_INTERVAL:
            _publish_status()
            last_heartbeat = now
        _maybe_rediscover()
        shutdown_at = _device_config.get("shutdown_at")
        if shutdown_at and _clock_synced():
            nowdt = datetime.now()
            today = nowdt.strftime("%Y-%m-%d")
            if nowdt.strftime("%H:%M") == shutdown_at and last_scheduled_shutdown_date != today:
                last_scheduled_shutdown_date = today
                _do_shutdown(f"programmato {shutdown_at}")
        time.sleep(1)

    _mqtt.loop_stop()
    _mqtt.disconnect()
    print("[GAIA Agent] Terminato.")


if __name__ == "__main__":
    main()
