#!/bin/bash
# Sincronizza pi/{yolo,mediapipe,voice,camera,agent} verso OPS -- stesso
# principio di deploy_ops_web.sh: Node-RED su OPS gira in un container
# Docker che monta C:\gaia-docker-cfg\core-node-0 come /home/core/core-node-0
# (verificato dal vivo 2026-09-13 via `docker inspect gaia-nodered-test`),
# lo stesso path letto dal flow "GET /gaia/ota/:filename" (PI_BASE) per
# servire gli aggiornamenti OTA ai Pi. A differenza di web/, questa cartella
# non aveva MAI avuto uno script di sync dedicato: e' rimasta ferma a
# qualunque copia iniziale del mount, quindi l'OTA serviva codice vecchio
# di settimane senza nessun errore visibile (trovato dal vivo mentre si
# cercava di aggiornare un Pi via OTA: agent.py/discovery.py serviti da
# OPS non contenevano nessuno dei fix appena fatti).
#
# Solo le 5 directory che l'endpoint OTA sa davvero servire
# (ALLOWED_SERVICES nel flow Node-RED) -- non l'intero pi/, che include
# anche kiosk/screen/mediaplayer/herbarium/provision (non OTA-abili) e i
# venv Python di yolo/mediapipe/voice (grossi, inutili su OPS: l'OTA serve
# solo i sorgenti .py, non esegue nulla li').
#
# rsync locale (Core→staging, esclude venv/__pycache__/.git) poi scp verso
# OPS (Windows/OpenSSH, rsync non e' detto sia installato li' -- stesso
# motivo di deploy_ops_web.sh).
set -euo pipefail

# 16/12/2026: lo stack "Gaia Portable" (gaia-portable-nodered, porta 1881) monta la stessa
# cartella C:\gaia-docker-cfg\core-node-0: la destinazione non cambia. OPS si cerca prima
# via Tailscale (in trasferta e' l'unica via) e si controlla l'hostname: l'IP LAN storico
# 192.168.1.240 a casa puo' averlo un'altra macchina (il 16/12 la touring).
REPO="$(cd "$(dirname "$0")/.." && pwd)"
OPS_TAILSCALE="${OPS_TAILSCALE:-100.91.251.83}"
OPS_LAN="${OPS_LAN:-192.168.1.240}"
OPS_HOSTNAME="SilverMini2"
NR_PORT=1881
SSH_OPTS=(-o BatchMode=yes -o ConnectTimeout=6 -o LogLevel=ERROR)
OPS_HOST=""
for h in "$OPS_TAILSCALE" "$OPS_LAN"; do
    name=$(ssh "${SSH_OPTS[@]}" "vsvis@$h" hostname 2>/dev/null | tr -d '\r' || true)
    if [ "$name" = "$OPS_HOSTNAME" ]; then OPS_HOST="$h"; break; fi
    [ -n "$name" ] && echo "  $h risponde ma e' \"$name\", non OPS: salto"
done
[ -n "$OPS_HOST" ] || { echo "ERRORE: OPS ($OPS_HOSTNAME) non raggiungibile via SSH" >&2; exit 1; }
OPS_PI_DEST="C:/gaia-docker-cfg/core-node-0/pi"

STAGING=$(mktemp -d)
trap 'rm -rf "$STAGING"' EXIT

for svc in yolo mediapipe voice camera agent; do
    mkdir -p "$STAGING/$svc"
    # rsync dove c'e' (Core); altrimenti (Git Bash sulla touring) copia e toglie gli stessi file
    if command -v rsync >/dev/null; then
        rsync -a --exclude 'venv' --exclude '__pycache__' --exclude '*.pyc' \
            "$REPO/pi/$svc/" "$STAGING/$svc/"
    else
        tar -C "$REPO/pi/$svc" --exclude venv --exclude __pycache__ --exclude '*.pyc' -cf - . | tar -C "$STAGING/$svc" -xf -
    fi
done

echo "Deploy pi/{yolo,mediapipe,voice,camera,agent} su OPS (${OPS_HOST})..."
# Le sottocartelle esistono gia' (l'OTA le serve gia' oggi, solo stantie) --
# nessun mkdir preventivo necessario.
for svc in yolo mediapipe voice camera agent; do
    scp "${SSH_OPTS[@]}" -q -r "$STAGING/$svc"/* "vsvis@${OPS_HOST}:${OPS_PI_DEST}/${svc}/"
done

echo "--- verifica (endpoint OTA reale) ---"
for f in agent/agent.py agent/discovery.py yolo/main.py mediapipe/mediapipe_node.py voice/main.py; do
    code=$(curl -s -o /dev/null -w "%{http_code}" "http://${OPS_HOST}:${NR_PORT}/gaia/ota/$f")
    echo "  $f -> HTTP $code"
done
