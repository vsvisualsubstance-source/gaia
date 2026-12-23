#!/usr/bin/env python3
"""
Risolve host e porta di Node-RED (Core prima, poi OPS -- vedi CANDIDATES) prima
di avviare il chiosco: prova prima la LAN, poi Tailscale, via net_resolve.py.

Scritto perche' il default storico in gaia-kiosk.service costruiva l'URL
da MQTT_HOST (l'host del broker, su Core) invece che dall'host di
Node-RED (su OPS dal cutover dell'8/8) -- funzionava per coincidenza
quando tutto girava sulla stessa macchina, sbagliato da allora. Inoltre
non aveva NESSUN fallback: un Pi non piu' sulla LAN di OPS (isolamento
WiFi/AP, o semplicemente altrove) restava bloccato su una pagina che non
carica mai, anche con Tailscale perfettamente funzionante (trovato dal
vivo 2026-09-13, Pi ingresso).

Scrive SOLO /etc/gaia/nodered_host.conf (auto-gestito, mai a mano) --
NON tocca /etc/gaia/kiosk.conf, che resta lo spazio dell'utente per un
override esplicito (es. puntare a una pagina diversa), sempre a priorita'
massima nel default shell di gaia-kiosk.service.
"""
import os
import shlex
import sys
import urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import net_resolve  # noqa: E402

# 18/12/2026: dal 16/12 Gaia a casa e' il Node-RED del Core (:1880); OPS e' lo stack
# portable (:1881) e l'IP LAN storico 192.168.1.240 a casa puo' averlo un'altra macchina
# (la touring), quindi OPS si prova solo via Tailscale e per ultimo.
CANDIDATES = [
    {"kind": "lan", "host": "192.168.1.142", "port": 1880},        # Core LAN
    {"kind": "tailscale", "host": "100.94.220.65", "port": 1880},  # Core Tailscale
    {"kind": "tailscale", "host": "100.91.251.83", "port": 1881},  # OPS portable
]

OUT_FILE = "/etc/gaia/nodered_host.conf"
OFFLINE_PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "offline.html")


def welcome_url(host, port, room):
    return f"http://{host}:{port}/welcome.html?cam=localhost&room={room}"


def main():
    room = os.getenv("CAMERA_NAME", "cucina")
    host = net_resolve.resolve_best("kiosk-nodered", CANDIDATES)
    port = next((c["port"] for c in CANDIDATES if c["host"] == host), None)
    if host and port:
        url = welcome_url(host, port, room)
    else:
        # 19/12/2026: nessun Node-RED raggiungibile -> pagina locale (ora, stanza,
        # camera) che passa da sola alla Welcome appena uno dei candidati risponde,
        # invece di una pagina d'errore di Chromium che non si riprende mai.
        host, port = CANDIDATES[0]["host"], CANDIDATES[0]["port"]
        nxt = "|".join(welcome_url(c["host"], c["port"], room) for c in CANDIDATES)
        url = "file://" + OFFLINE_PAGE + "?" + urllib.parse.urlencode({"room": room, "next": nxt})
    os.makedirs(os.path.dirname(OUT_FILE), exist_ok=True)
    with open(OUT_FILE, "w") as f:
        f.write(f"NODERED_HOST={host}\nNODERED_PORT={port}\nKIOSK_DEFAULT_URL={shlex.quote(url)}\n")
    print(f"[resolve_url] kiosk -> {url}")


if __name__ == "__main__":
    main()
