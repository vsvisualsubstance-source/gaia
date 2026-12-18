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
import sys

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


def main():
    host = net_resolve.resolve_best("kiosk-nodered", CANDIDATES)
    # Nessun candidato raggiungibile: meglio un default esplicito (Core LAN) che
    # nessun valore -- il chiosco mostrera' un errore di connessione
    # invece di un URL vuoto/malformato, e ritentera' al prossimo restart.
    port = next((c["port"] for c in CANDIDATES if c["host"] == host), None)
    if not host or not port:
        host, port = CANDIDATES[0]["host"], CANDIDATES[0]["port"]
    os.makedirs(os.path.dirname(OUT_FILE), exist_ok=True)
    with open(OUT_FILE, "w") as f:
        f.write(f"NODERED_HOST={host}\nNODERED_PORT={port}\n")
    print(f"[resolve_url] Node-RED risolto: {host}:{port}")


if __name__ == "__main__":
    main()
