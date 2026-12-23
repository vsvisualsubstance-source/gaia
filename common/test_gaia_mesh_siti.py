"""Prova della fase 4 di gaia_mesh.py: tre siti legati tra i loro hub (docs/mqtt-distribuito.md "Prova").

Servono quattro mosquitto su 127.0.0.1:21881-21884 (come per test_gaia_mesh.py, con i=1..4), poi:
    python common/test_gaia_mesh_siti.py
Siti di prova, tutti su 127.0.0.1 (il sito si riconosce dal nome, non dalla rete):
    casa:   core (100)
    genova: ops (80) + pi (10, mai hub)
    terzo:  t3 (60)
"""
import os
import subprocess
import sys
import time

import paho.mqtt.client as mqtt

from test_gaia_mesh import Ear, check, fail, pub, state, wait

HERE = os.path.dirname(os.path.abspath(__file__))
# nome: (sito, prio, broker, udp, fed, puo' essere hub)
NODES = {"core": ("casa", 100, 21881, 28891, 28881, True),
         "ops": ("genova", 80, 21882, 28892, 28882, True),
         "pi": ("genova", 10, 21883, 28893, 28883, False),
         "t3": ("terzo", 60, 21884, 28894, 28884, True)}
PROCS = {}
port = {n: v[2] for n, v in NODES.items()}


def start(name):
    site, prio, mq, udp, fed, hub = NODES[name]
    args = [os.environ.get("GAIA_MESH_TEST_PY") or sys.executable, os.path.join(HERE, "gaia_mesh.py"), "--node", name,
            "--prio", str(prio), "--site", site, "--mqtt", f"127.0.0.1:{mq}", "--udp-port", str(udp),
            "--udp-bind", "127.0.0.1", "--fed-port", str(fed), "--no-broadcast"]
    if not hub:
        args.append("--no-hub")
    for n, (s, _, _, u, _, h) in NODES.items():
        if n == name:
            continue
        if s == site:
            args += ["--peer", f"127.0.0.1:{u}"]
        elif hub and h:
            args += ["--remote", f"127.0.0.1:{u}"]   # come gli IP Tailscale degli altri siti
    log = open(os.path.join(os.environ.get("TEMP", "."), f"gaia-mesh-siti-{name}.log"), "w")
    PROCS[name] = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)


def stop(name):
    p = PROCS.pop(name, None)
    if p:
        p.terminate()
        p.wait(5)


def clear_retained():
    for mq in port.values():
        for t in ["gaia/test/sr", "gaia/test/srlate"] + [f"gaia/mesh/{n}/state" for n in NODES]:
            pub(mq, t, b"", retain=True)


def fed(name):
    return (state(port[name], name) or {}).get("fed") or {}


def once(ears, topic, who):
    return wait(lambda: all(ears[n].n(topic) == 1 for n in who), 10)


def main():
    clear_retained()
    for n in NODES:
        start(n)
    check(wait(lambda: fed("ops").get("target") == "core" and fed("t3").get("target") == "core"
               and fed("core").get("links") == ["ops", "t3"], 25),
          f"super-hub core, ops e t3 collegati: core {fed('core')}, ops {fed('ops')}, t3 {fed('t3')}")
    check((state(port["pi"], "pi") or {}).get("hub") == "ops" and not fed("pi").get("links"),
          "il pi segue l'hub del suo sito (ops) e non ha collegamenti tra siti")
    ears = {n: Ear(p) for n, p in port.items()}
    time.sleep(0.8)
    every = list(NODES)

    # 1. dalla foglia di genova a tutti i siti, una volta sola
    pub(port["pi"], "gaia/test/s1", "dal pi")
    ok = once(ears, "gaia/test/s1", every)
    time.sleep(1.5)
    check(ok and all(ears[n].n("gaia/test/s1") == 1 for n in every), f"pi -> tutti i siti una volta: {[ears[n].n('gaia/test/s1') for n in every]}")

    # 2. dal terzo sito: passa dal super-hub e arriva anche a genova e al pi
    pub(port["t3"], "gaia/test/s2", "da t3")
    ok = once(ears, "gaia/test/s2", every)
    time.sleep(1.5)
    check(ok and all(ears[n].n("gaia/test/s2") == 1 for n in every), f"t3 -> core -> genova una volta: {[ears[n].n('gaia/test/s2') for n in every]}")

    # 3. dal super-hub
    pub(port["core"], "gaia/test/s3", "dal core")
    ok = once(ears, "gaia/test/s3", every)
    time.sleep(1.5)
    check(ok and all(ears[n].n("gaia/test/s3") == 1 for n in every), f"core -> tutti una volta: {[ears[n].n('gaia/test/s3') for n in every]}")

    # 4. retained tra siti
    pub(port["t3"], "gaia/test/sr", "stato t3", retain=True)
    time.sleep(1.0)
    late = Ear(port["pi"])
    check(wait(lambda: late.last("gaia/test/sr") == ("stato t3", True), 5), "retained da t3 trovato da un nuovo client sul pi")
    late.close()

    # 5. gaia/local/# resta a casa
    pub(port["ops"], "gaia/local/s", "solo ops")
    time.sleep(1.5)
    check(ears["ops"].n("gaia/local/s") == 1 and all(ears[n].n("gaia/local/s") == 0 for n in ("core", "pi", "t3")),
          "gaia/local/# non esce dal broker")

    # 6. il super-hub se ne va: ops (80) prende il posto, t3 si collega a lui
    stop("core")
    check(wait(lambda: fed("t3").get("target") == "ops" and "ops" in fed("t3").get("links", []), 25),
          f"core fermo: super-hub ops, t3 collegato ({fed('t3')})")
    pub(port["t3"], "gaia/test/s6", "senza core")
    ok = once(ears, "gaia/test/s6", ["ops", "pi", "t3"])
    time.sleep(1.5)
    check(ok and all(ears[n].n("gaia/test/s6") == 1 for n in ("ops", "pi", "t3")), "t3 -> pi via ops, una volta")

    # 7. il core torna
    start("core")
    check(wait(lambda: fed("ops").get("target") == "core" and fed("t3").get("target") == "core"
               and fed("core").get("links") == ["ops", "t3"], 25), f"core di nuovo super-hub: {fed('core')}")
    ears["core"].close()
    ears["core"] = Ear(port["core"])
    time.sleep(0.8)
    pub(port["pi"], "gaia/test/s7", "di nuovo")
    ok = once(ears, "gaia/test/s7", every)
    time.sleep(1.5)
    check(ok and all(ears[n].n("gaia/test/s7") == 1 for n in every), f"pi -> tutti dopo il ritorno: {[ears[n].n('gaia/test/s7') for n in every]}")

    # 8. raffica: 300 messaggi dal pi al terzo sito, nessun doppione
    c = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2)
    c.connect("127.0.0.1", port["pi"])
    c.loop_start()
    for i in range(300):
        c.publish("gaia/test/sburst", str(i), qos=1)
    time.sleep(0.5)
    c.loop_stop()
    c.disconnect()
    check(wait(lambda: ears["t3"].n("gaia/test/sburst") == 300, 15), f"raffica: {ears['t3'].n('gaia/test/sburst')}/300 a t3")
    time.sleep(1.5)
    check(all(ears[n].n("gaia/test/sburst") == 300 for n in every), f"raffica senza doppioni: {[ears[n].n('gaia/test/sburst') for n in every]}")

    for e in ears.values():
        e.close()


if __name__ == "__main__":
    try:
        main()
    finally:
        for n in list(PROCS):
            stop(n)
        clear_retained()
    print("FALLITO" if fail else "tutto ok", flush=True)
    sys.exit(1 if fail else 0)
