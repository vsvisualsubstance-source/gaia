#!/bin/bash
# Deploy delle pagine web di Gaia servite da OPS -- stesso principio di
# deploy_ops_nodered.sh.
#
# 16/12/2026: OPS gira lo stack "Gaia Portable" (ops/gaia-portable/docker-compose.yml):
# il container gaia-portable-nodered serve come cartella statica (porta 1881)
# C:\gaia-docker-cfg\gaia-portable-web. Dal 23/12/2026 e' la stessa cartella web/ del Core:
# porte e IP li sceglie web/gaia-config.js dalla porta della pagina (1881 = OPS), niente piu'
# copia adattata a mano in ops/gaia-portable/web/.
# Il vecchio schema (web/ copiato in C:\gaia-docker-cfg\core-node-0\web per il container
# gaia-nodered-test) e' fermo da ottobre.
#
# Copia solo i file cambiati (confronto senza badare ai fine riga), non tocca quelli che
# esistono solo su OPS (qr/, backup .bak_*). Node-RED serve i file subito, senza riavvio.
#
#   bash scripts/deploy_ops_web.sh             deploy
#   bash scripts/deploy_ops_web.sh --dry-run   elenca cosa cambierebbe
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$REPO/web"
DEST="C:/gaia-docker-cfg/gaia-portable-web"
DRY=0; [ "${1:-}" = "--dry-run" ] && DRY=1
# Tailscale per primo (in trasferta e' l'unica via); l'IP LAN storico solo se e' davvero OPS
OPS_TAILSCALE="${OPS_TAILSCALE:-100.91.251.83}"
OPS_LAN="${OPS_LAN:-192.168.1.240}"
OPS_HOSTNAME="SilverMini2"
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
[ -n "$OPS_HOST" ] || { echo "ERRORE: OPS ($OPS_HOSTNAME) non raggiungibile via SSH" >&2; exit 1; }
echo "OPS: $OPS_HOST ($OPS_HOSTNAME)"

TMP="$(mktemp -d -t gaia-ops-web-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT
scp "${SSH_OPTS[@]}" -q -r "vsvis@$OPS_HOST:$DEST" "$TMP/ops"

"$PY" - "$SRC" "$TMP/ops" > "$TMP/changed.txt" << 'PYEOF'
import os, sys, hashlib
src, ops = sys.argv[1:3]
h = lambda p: hashlib.md5(open(p, 'rb').read().replace(b'\r\n', b'\n')).hexdigest()
for d, _, fs in os.walk(src):
    for f in fs:
        p = os.path.join(d, f); rel = os.path.relpath(p, src).replace('\\', '/')
        if rel == 'README.md' or rel.startswith('qr/') or '.bak' in rel:
            continue
        o = os.path.join(ops, rel)
        if not os.path.exists(o) or h(p) != h(o):
            print(rel)
PYEOF

if [ ! -s "$TMP/changed.txt" ]; then echo "Pagine su OPS gia' uguali al repo: niente da copiare"; exit 0; fi
echo "Da copiare:"; sed 's/^/  /' "$TMP/changed.txt"
if [ "$DRY" = 1 ]; then echo "--dry-run: niente copiato"; exit 0; fi

while read -r rel; do
  rel="${rel%$'\r'}"   # python su Windows scrive CRLF
  dir=$(dirname "$rel")
  if [ "$dir" != "." ]; then
    ssh "${SSH_OPTS[@]}" "vsvis@$OPS_HOST" "if not exist \"${DEST//\//\\}\\${dir//\//\\}\" mkdir \"${DEST//\//\\}\\${dir//\//\\}\"" >/dev/null
  fi
  scp "${SSH_OPTS[@]}" -q "$SRC/$rel" "vsvis@$OPS_HOST:$DEST/$rel"
done < "$TMP/changed.txt"
echo "Copiati $(wc -l < "$TMP/changed.txt") file in $DEST (serviti subito su :1881)"
