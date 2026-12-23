"""Copia i moduli comuni (common/) accanto ai servizi che li usano.

Ogni servizio Python (agent dei Pi, servizi dei Pi, agent Windows, Mac) e' un'unita' di deploy a se'
(rsync/OTA di una cartella), quindi i moduli condivisi stanno in copia accanto a ognuno. La copia
canonica e' in common/: si modifica quella e si lancia questo script.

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
    "net_resolve.py": [
        "pi/agent", "pi/kiosk", "ops/agent", "minipc", "minipc/script",
        "minipc/installation", "minipc/tdstudio",
    ],
}


def main() -> int:
    check = "--check" in sys.argv[1:]
    bad = 0
    for name, dirs in COPIES.items():
        canon = (ROOT / "common" / name).read_bytes().replace(b"\r\n", b"\n")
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
