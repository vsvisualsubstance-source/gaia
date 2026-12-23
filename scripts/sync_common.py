"""Copia i moduli comuni (common/) accanto ai servizi che li usano.

Ogni servizio Python (agent dei Pi, servizi dei Pi, agent Windows, Mac) e' un'unita' di deploy a se'
(rsync/OTA di una cartella), quindi i moduli condivisi stanno in copia accanto a ognuno. La copia
canonica e' in common/: si modifica quella e si lancia questo script.
Stessa cosa per le pagine DMX del Pi: la copia canonica e' in web/ (servita da Core e OPS), il Pi
ne serve una sua in pi/dmx/www (porta 8099) insieme a gaia-config.js.

    python scripts/sync_common.py           copia common/ -> tutte le copie
    python scripts/sync_common.py --check   esce con 1 se una copia e' diversa (prima di un commit)
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

COPIES = {
    "discovery.py": [
        "pi/agent", "pi/yolo", "pi/mediapipe", "pi/voice", "pi/herbarium",
        "ops/agent", "minipc/installation", "minipc/tdstudio",
    ],
    "gaia_mesh.py": ["pi/dmx"],
    "net_resolve.py": [
        "pi/agent", "pi/kiosk", "ops/agent", "minipc", "minipc/script",
        "minipc/installation", "minipc/tdstudio",
    ],
}
# file canonici fuori da common/: percorso -> cartelle delle copie
WEB_COPIES = {
    "web/gaia-config.js": ["pi/dmx/www"],
    "web/dmx-touch.html": ["pi/dmx/www"],
    "web/dmx-editor.html": ["pi/dmx/www"],
}


def main() -> int:
    check = "--check" in sys.argv[1:]
    bad = 0
    items = [("common/" + n, d) for n, d in COPIES.items()] + list(WEB_COPIES.items())
    for src, dirs in items:
        name = src.rsplit("/", 1)[-1]
        canon = (ROOT / src).read_bytes().replace(b"\r\n", b"\n")
        for d in dirs:
            dst = ROOT / d / name
            cur = dst.read_bytes().replace(b"\r\n", b"\n") if dst.exists() else None
            if cur == canon:
                continue
            if check:
                print(f"diverso: {d}/{name}")
                bad += 1
            else:
                dst.write_bytes(canon)
                print(f"aggiornato: {d}/{name}")
    if check and not bad:
        print("copie uguali a common/")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
