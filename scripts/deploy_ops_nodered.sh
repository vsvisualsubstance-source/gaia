#!/bin/bash
# Deploy di node-red/flows.json sul Node-RED di OPS -- SEMPRE passare da qui, mai un
# deploy manuale via ssh+curl.
#
# 16/12/2026: OPS e' in trasferta (Genova), isolato: non vede Core ne' la touring, si
# raggiunge solo via Tailscale. Gira lo stack "Gaia Portable" (ops/gaia-portable/
# docker-compose.yml): Node-RED `gaia-portable-nodered` sulla porta 1881 col SUO broker
# (servizio Docker `mosquitto`), la sua memoria (:8000) e il suo qdrant. Gaia su OPS e'
# un cervello a se': la sola patch e' il broker MQTT `localhost` -> `mosquitto`.
# Il vecchio schema (container gaia-nodered-test su 1880, broker/OpenHAB/memoria sul Core
# 192.168.1.142) e' fermo da ottobre: non c'e' piu'.
#
# Cosa fa: controlla di parlare davvero con OPS (hostname), salva i flows attuali su OPS,
# copia il file su OPS e lo pubblica da li' (curl --data-binary @file: passato da stdin
# attraverso ssh+cmd.exe gli accenti e le emoji si rompevano, 16/12 tutti i flows di OPS
# avevano "Ã¨" al posto di "è"), poi rilegge i flows e li confronta con quelli mandati.
#
#   bash scripts/deploy_ops_nodered.sh             deploy
#   bash scripts/deploy_ops_nodered.sh --dry-run   prepara e confronta col deploy attuale, non pubblica
#
# Si lancia da qualunque macchina col repo (touring, Core) che raggiunga OPS via SSH.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
DRY=0; [ "${1:-}" = "--dry-run" ] && DRY=1
# Tailscale per primo: in trasferta e' l'unica via. L'IP LAN storico di OPS (192.168.1.240)
# a casa puo' essere preso da un'altra macchina (16/12 lo aveva la touring): si usa solo
# se risponde e l'hostname e' quello di OPS.
OPS_TAILSCALE="${OPS_TAILSCALE:-100.91.251.83}"
OPS_LAN="${OPS_LAN:-192.168.1.240}"
OPS_HOSTNAME="SilverMini2"
NR_PORT=1881
NR_CONTAINER="gaia-portable-nodered"
BROKER="mosquitto"
SSH_OPTS=(-o BatchMode=yes -o ConnectTimeout=6 -o LogLevel=ERROR)

PY=""
for c in python3 python; do if command -v "$c" >/dev/null && "$c" -c 1 2>/dev/null; then PY="$c"; break; fi; done
[ -n "$PY" ] || { echo "ERRORE: serve python3 (o python)" >&2; exit 1; }

OPS_HOST=""
for h in "$OPS_TAILSCALE" "$OPS_LAN"; do
  name=$(ssh "${SSH_OPTS[@]}" "vsvis@$h" hostname 2>/dev/null | tr -d '\r' || true)
  if [ "$name" = "$OPS_HOSTNAME" ]; then OPS_HOST="$h"; break; fi
  [ -n "$name" ] && echo "  $h risponde ma e' \"$name\", non OPS: salto"
done
[ -n "$OPS_HOST" ] || { echo "ERRORE: OPS ($OPS_HOSTNAME) non raggiungibile via SSH ($OPS_TAILSCALE, $OPS_LAN)" >&2; exit 1; }
ops() { ssh "${SSH_OPTS[@]}" "vsvis@$OPS_HOST" "$@"; }
echo "OPS: $OPS_HOST ($OPS_HOSTNAME)"

TMP="$(mktemp -d -t gaia-ops-nodered-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT
STAMP=$(date +%Y%m%d-%H%M%S)

# flows attuali (backup locale e su OPS)
ops "curl -s -f http://localhost:$NR_PORT/flows" > "$TMP/before.json" \
  || { echo "ERRORE: Node-RED di OPS non risponde su $NR_PORT" >&2; exit 1; }

# patch: solo il broker
"$PY" - "$REPO/node-red/flows.json" "$TMP/deploy.json" "$TMP/before.json" "$BROKER" << 'PYEOF'
import json, sys
src, dst, before, broker = sys.argv[1:5]
flows = json.load(open(src, encoding='utf-8'))
n = 0
for x in flows:
    if x.get('type') == 'mqtt-broker':
        x['broker'] = broker; n += 1
if n == 0:
    sys.exit('ERRORE: nessun nodo mqtt-broker nei flows')
open(dst, 'w', encoding='utf-8', newline='\n').write(json.dumps(flows, ensure_ascii=False, indent=4))
old = {x['id']: x for x in json.load(open(before, encoding='utf-8'))}
new = {x['id']: x for x in flows}
changed = sum(1 for k in new if k in old and old[k] != new[k])
print(f"Flows: {len(new)} nodi (su OPS ora {len(old)}): {len(set(new) - set(old))} nuovi, "
      f"{len(set(old) - set(new))} tolti, {changed} cambiati; broker -> {broker}")
s = json.dumps(list(old.values()), ensure_ascii=False)
if 'Ã' in s or 'ðŸ' in s:
    print("  Nota: i flows su OPS hanno accenti/emoji rotti: il deploy li sistema")
PYEOF

if [ "$DRY" = 1 ]; then echo "--dry-run: niente pubblicato"; exit 0; fi

ops "if not exist C:\\Users\\vsvis\\gaia-backup mkdir C:\\Users\\vsvis\\gaia-backup" >/dev/null
scp "${SSH_OPTS[@]}" -q "$TMP/before.json" "vsvis@$OPS_HOST:C:/Users/vsvis/gaia-backup/nodered-flows-$STAMP.json"
scp "${SSH_OPTS[@]}" -q "$TMP/deploy.json" "vsvis@$OPS_HOST:C:/Users/vsvis/gaia-backup/nodered-flows-deploy.json"
echo "Backup su OPS: C:\\Users\\vsvis\\gaia-backup\\nodered-flows-$STAMP.json"

# Niente apici singoli: la sessione SSH su Windows passa per cmd.exe, che non li
# interpreta come quoting shell. Solo apici doppi con escape.
CODE=$(ops "curl -s -o NUL -w \"%{http_code}\" -X POST http://localhost:$NR_PORT/flows -H \"Node-RED-Deployment-Type: full\" -H \"Content-Type: application/json; charset=utf-8\" --data-binary @C:\\Users\\vsvis\\gaia-backup\\nodered-flows-deploy.json")
echo "Deploy: HTTP $CODE"
[ "$CODE" = "204" ] || { echo "ERRORE: deploy non riuscito (atteso 204)" >&2; exit 1; }

sleep 3
ops "curl -s http://localhost:$NR_PORT/flows" > "$TMP/after.json"
"$PY" - "$TMP/deploy.json" "$TMP/after.json" << 'PYEOF'
import json, sys
a = {x['id']: x for x in json.load(open(sys.argv[1], encoding='utf-8'))}
b = {x['id']: x for x in json.load(open(sys.argv[2], encoding='utf-8'))}
if a != b:
    sys.exit(f"ERRORE: i flows riletti da OPS non sono quelli mandati ({len(b)} nodi)")
print(f"Verifica: {len(b)} nodi su OPS, identici a quelli mandati (accenti compresi)")
PYEOF
echo "--- broker (log di $NR_CONTAINER) ---"
ops "docker logs --since 1m $NR_CONTAINER 2>&1" | grep -i -E "mqtt|error" | tail -5 || true
