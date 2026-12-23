"""Prova di gaia_mesh.py con tre broker veri (docs/mqtt-distribuito.md "Prova").

Servono tre mosquitto su 127.0.0.1:21881-21883, per esempio:
    for i in 1 2 3; do docker run -d --name gaia-mesh-test-$i -p 127.0.0.1:2188$i:1883 \
        -v <cartella>/mosquitto.conf:/mosquitto/config/mosquitto.conf eclipse-mosquitto; done
(mosquitto.conf: "listener 1883" e "allow_anonymous true"), poi:
    python common/test_gaia_mesh.py
I gaia-mesh di prova ascoltano solo su 127.0.0.1 (UDP 28891-28893), niente broadcast in LAN.
"""
import json
import os
import subprocess
import sys
import threading
import time

import paho.mqtt.client as mqtt

HERE = os.path.dirname(os.path.abspath(__file__))
NODES = {"core": (100, 21881, 28891), "touring": (60, 21882, 28892), "pi": (10, 21883, 28893)}
PROCS = {}
fail = []


def check(ok, msg):
    print(("ok     " if ok else "ERRORE ") + msg, flush=True)
    if not ok:
        fail.append(msg)


def start(name):
    prio, port, udp = NODES[name]
    peers = [f"127.0.0.1:{u}" for n, (_, _, u) in NODES.items() if n != name]
    # GAIA_MESH_TEST_PY: un altro python per i gaia-mesh (es. con paho 1.6, come sul Pi)
    args = [os.environ.get("GAIA_MESH_TEST_PY") or sys.executable, os.path.join(HERE, "gaia_mesh.py"), "--node", name, "--prio", str(prio),
            "--mqtt", f"127.0.0.1:{port}", "--udp-port", str(udp), "--udp-bind", "127.0.0.1", "--no-broadcast"]
    for p in peers:
        args += ["--peer", p]
    log = open(os.path.join(os.environ.get("TEMP", "."), f"gaia-mesh-{name}.log"), "w")
    PROCS[name] = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)


def stop(name):
    p = PROCS.pop(name, None)
    if p:
        p.terminate()
        p.wait(5)


class Ear:
    """client che ascolta un broker e conta i messaggi per topic"""

    def __init__(self, port):
        self.got = {}
        self.lock = threading.Lock()
        self.c = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, protocol=mqtt.MQTTv5)
        self.c.on_message = self._msg
        self.c.connect("127.0.0.1", port)
        self.c.subscribe("gaia/#", qos=1)
        self.c.loop_start()

    def _msg(self, _c, _u, m):
        with self.lock:
            self.got.setdefault(m.topic, []).append((m.payload.decode(), m.retain))

    def n(self, topic):
        with self.lock:
            return len(self.got.get(topic, []))

    def last(self, topic):
        with self.lock:
            v = self.got.get(topic)
            return v[-1] if v else None

    def close(self):
        self.c.loop_stop()
        self.c.disconnect()


def pub(port, topic, payload, retain=False):
    c = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2)   # MQTT 3.1.1, come i device di oggi
    c.connect("127.0.0.1", port)
    c.loop_start()
    c.publish(topic, payload, qos=1, retain=retain).wait_for_publish(3)
    c.loop_stop()
    c.disconnect()


def state(port, node):
    e = Ear(port)
    time.sleep(0.6)
    v = e.last(f"gaia/mesh/{node}/state")
    e.close()
    return json.loads(v[0]) if v else None


def wait(cond, t=12.0):
    end = time.time() + t
    while time.time() < end:
        if cond():
            return True
        time.sleep(0.2)
    return False


def clear_retained():
    for _, port, _ in NODES.values():
        for t in ("gaia/test/r", "gaia/test/late", "gaia/mesh/core/state", "gaia/mesh/touring/state", "gaia/mesh/pi/state"):
            pub(port, t, b"", retain=True)


def elect_test():
    """0. chi e' l'hub (senza broker)"""
    sys.path.insert(0, HERE)
    import gaia_mesh as gm
    P = lambda pr, ch=True: {"prio": pr, "can_hub": ch}
    check(gm.elect("core", 100, {"touring": P(60)}) == "core", "elezione: core su touring")
    check(gm.elect("touring", 60, {"pi": P(10, False), "core": P(100)}) == "core", "elezione: core anche con un pi")
    check(gm.elect("touring", 60, {"pi": P(99, False)}) == "touring", "elezione: un pi non e' mai hub, anche con priorita' alta")
    check(gm.elect("pi1", 10, {"pi2": P(10, False)}, False) == "pi1", "elezione: due pi da soli restano da soli")
    check(gm.elect("pi1", 10, {"touring": P(60)}, False) == "touring", "elezione: il pi segue il touring")


def main():
    elect_test()
    clear_retained()
    for n in NODES:
        start(n)
    port = {n: v[1] for n, v in NODES.items()}
    check(wait(lambda: (state(port["pi"], "pi") or {}).get("hub") == "core" and (state(port["touring"], "touring") or {}).get("up")),
          "hub eletto: core (priorita' 100), touring e pi collegati")
    ears = {n: Ear(p) for n, p in port.items()}
    time.sleep(0.8)

    # 1. dal Pi (foglia) a tutti, una volta sola
    pub(port["pi"], "gaia/test/a", "dal pi")
    check(wait(lambda: ears["core"].n("gaia/test/a") == 1 and ears["touring"].n("gaia/test/a") == 1), "pi -> core e touring")
    time.sleep(1.5)
    check(all(ears[n].n("gaia/test/a") == 1 for n in NODES), f"una volta sola: {[ears[n].n('gaia/test/a') for n in NODES]}")

    # 2. dall'hub alle foglie
    pub(port["core"], "gaia/test/b", "dal core")
    check(wait(lambda: ears["pi"].n("gaia/test/b") == 1 and ears["touring"].n("gaia/test/b") == 1), "core -> touring e pi")

    # 3. retained: chi arriva dopo su un'altra foglia lo trova
    pub(port["touring"], "gaia/test/r", "stato", retain=True)
    time.sleep(1.0)
    late = Ear(port["pi"])
    check(wait(lambda: late.last("gaia/test/r") == ("stato", True), 5), "retained da touring trovato da un nuovo client sul pi")
    late.close()

    # 4. escluso: gaia/local/# resta sul suo broker
    pub(port["touring"], "gaia/local/x", "solo qui")
    time.sleep(1.5)
    check(ears["touring"].n("gaia/local/x") == 1 and ears["core"].n("gaia/local/x") == 0 and ears["pi"].n("gaia/local/x") == 0,
          "gaia/local/# non esce")

    # 5. l'hub se ne va: touring diventa hub, pi lo segue
    stop("core")
    check(wait(lambda: (state(port["pi"], "pi") or {}).get("hub") == "touring" and (state(port["pi"], "pi") or {}).get("up"), 20),
          "core fermo: hub touring")
    pub(port["pi"], "gaia/test/c", "dopo")
    check(wait(lambda: ears["touring"].n("gaia/test/c") == 1), "pi -> touring col nuovo hub")
    time.sleep(1.5)
    check(ears["pi"].n("gaia/test/c") == 1, f"niente eco sul pi: {ears['pi'].n('gaia/test/c')}")

    # 6. il core torna: hub di nuovo, il retained nato durante la separazione resta all'hub
    pub(port["core"], "gaia/test/late", "core da solo", retain=True)
    start("core")
    check(wait(lambda: (state(port["touring"], "touring") or {}).get("hub") == "core" and (state(port["touring"], "touring") or {}).get("up"), 20),
          "core di nuovo: hub core")
    late = Ear(port["pi"])
    check(wait(lambda: late.last("gaia/test/late") == ("core da solo", True), 6), "retained del core arriva al pi")
    late.close()

    # 7. raffica: 300 messaggi dal pi, tutti al touring, nessun doppione
    c = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2)
    c.connect("127.0.0.1", port["pi"])
    c.loop_start()
    for i in range(300):
        c.publish("gaia/test/burst2", str(i), qos=1)
    time.sleep(0.5)
    c.loop_stop()
    c.disconnect()
    check(wait(lambda: ears["touring"].n("gaia/test/burst2") == 300, 10), f"raffica: {ears['touring'].n('gaia/test/burst2')}/300 al touring")
    time.sleep(1.5)
    check(ears["core"].n("gaia/test/burst2") == 300 and ears["pi"].n("gaia/test/burst2") == 300,
          f"raffica senza doppioni: core {ears['core'].n('gaia/test/burst2')}, pi {ears['pi'].n('gaia/test/burst2')}")

    for e in ears.values():
        e.close()
    for n in list(PROCS):
        stop(n)
    loop_test()


def loop_test():
    """8. due nodi che si credono l'uno l'hub dell'altro (succede per un attimo mentre l'hub cambia):
    il messaggio non torna indietro e non gira all'infinito"""
    sys.path.insert(0, HERE)
    import gaia_mesh as gm
    a = gm.Mesh(gm.Config(node="a", prio=1, mqtt_port=21881, udp_port=28894, udp_bind="127.0.0.1", broadcast=False))
    b = gm.Mesh(gm.Config(node="b", prio=1, mqtt_port=21882, udp_port=28895, udp_bind="127.0.0.1", broadcast=False))
    a.peers["b"] = {"prio": 9, "host": "127.0.0.1", "port": 21882, "seen": 1e18}
    b.peers["a"] = {"prio": 9, "host": "127.0.0.1", "port": 21881, "seen": 1e18}
    time.sleep(1)
    a._set_hub("b")
    b._set_hub("a")
    time.sleep(2)
    ea, eb = Ear(21881), Ear(21882)
    time.sleep(0.5)
    pub(21881, "gaia/test/loop", "1")
    time.sleep(3)
    check(ea.n("gaia/test/loop") == 1, f"giro forzato: sul broker di partenza una volta sola ({ea.n('gaia/test/loop')})")
    check(1 <= eb.n("gaia/test/loop") <= 2, f"giro forzato: sull'altro al massimo due (due collegamenti in parallelo): {eb.n('gaia/test/loop')}")
    check(a.counts["loop"] + b.counts["loop"] >= 1, f"giro fermato: {a.counts} {b.counts}")
    for x in (a, b, ea, eb):
        x.close()


if __name__ == "__main__":
    try:
        main()
    finally:
        for n in list(PROCS):
            stop(n)
        clear_retained()
    print("FALLITO" if fail else "tutto ok", flush=True)
    sys.exit(1 if fail else 0)
