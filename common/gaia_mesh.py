#!/usr/bin/env python3
"""
gaia-mesh: i broker MQTT di Gaia (Core, OPS, touring, Pi) diventano uno solo quando sono sulla
stessa rete (docs/mqtt-distribuito.md). Gira accanto a ogni broker, al posto dei bridge mosquitto
scritti a mano.

- Annuncio: ogni gaia-mesh manda ogni 2 s un datagramma "GAIA_MESH {json}" (broadcast sulla porta
  del beacon, 8899, e ai peer scritti a mano); chi non si sente da 7 s e' uscito.
- Hub: tra i nodi vivi vince la priorita' piu' alta (a parita', il nome). Gli altri inoltrano
  gaia/# tra il loro broker e quello dell'hub: una stella, quindi niente giri e niente doppioni.
- Contro i giri (anche mentre l'hub cambia): ogni messaggio inoltrato porta la proprieta' MQTT 5
  "gaia-via" con i broker su cui e' gia' passato; non si porta mai su un broker che e' nell'elenco.
- Retained: entrando, un nodo prende quelli dell'hub e non spinge i suoi (retainHandling=2 sul
  broker locale): dopo una separazione vale lo stato dell'hub.
- Beacon: risponde anche a GAIA_DISCOVER come gaia_beacon.py (proto 1 + campi del mesh), cosi' un
  device trova il primo broker che c'e'. Con --no-hub (Pi: broker solo in locale) non risponde.
- Stato: gaia/mesh/<nodo>/state (retained) sul broker locale, quindi in tutto il mesh.
- Siti (fase 4): ogni nodo ha un sito (--site, di base "lan"). Un nodo di un altro sito, o che si
  sente solo via Tailscale, non entra nell'elezione della LAN. Gli hub dei siti scelgono tra loro un
  super-hub (stessa regola) e gli si collegano con un TCP diretto tra gaia-mesh (--fed-port, 8898:
  i broker in Docker di touring e OPS non si raggiungono da fuori). Il super-hub rilancia tra i siti.
  Basta scrivere da una parte i nodi dell'altro sito (--remote 100.x.x.x): l'altro impara dagli
  annunci. I retained non si riallineano all'apertura del collegamento (arrivano alla prossima
  pubblicazione).

    python gaia_mesh.py --node touring --prio 60 --mqtt 127.0.0.1:11883 --advertise-port 11883
    python gaia_mesh.py --config mesh.json        (stesse chiavi, vedi Config)

Le variabili GAIA_MESH_* fanno lo stesso (GAIA_MESH_NODE, _PRIO, _MQTT, _ADVERTISE_PORT, _UDP_PORT,
_UDP_BIND, _PEERS "host:porta,...", _BROADCAST 0/1, _HUB 0 = mai hub, _SITE, _REMOTES "host,...", _FED_PORT,
_TOPICS, _EXCLUDE).
"""
from __future__ import annotations

import argparse
import json
import os
import socket
import struct
import sys
import threading
import time
from dataclasses import dataclass, field

import paho.mqtt.client as mqtt
from paho.mqtt.packettypes import PacketTypes
from paho.mqtt.properties import Properties
from paho.mqtt.subscribeoptions import SubscribeOptions

PROTO = 2
MAGIC_DISCOVER = b"GAIA_DISCOVER"
MAGIC_MESH = b"GAIA_MESH "
VIA = "gaia-via"


@dataclass
class Config:
    node: str = socket.gethostname().lower()
    prio: int = 50                        # Core 100, OPS 80, touring 60, Pi 10
    mqtt_host: str = "127.0.0.1"          # broker locale, visto da qui
    mqtt_port: int = 1883
    advertise_port: int = 0               # porta del broker per gli altri (0 = mqtt_port)
    udp_port: int = 8899
    udp_bind: str = "0.0.0.0"
    broadcast: bool = True                # annunci in broadcast sulla LAN
    peers: list = field(default_factory=list)   # [("host", porta udp)]: prove, Tailscale
    topics: list = field(default_factory=lambda: ["gaia/#"])
    exclude: list = field(default_factory=lambda: ["gaia/local/#"])
    interval: float = 2.0
    ttl: float = 7.0
    admin_port: int = 0                   # solo il Core (gaia_admin :8765)
    local_host: str = "127.0.0.1"         # risposta del beacon a chi e' su questa macchina
    can_hub: bool = True                  # False: mai hub (Pi: il suo broker ascolta solo in locale)
    site: str = "lan"                     # sito (fase 4): l'elezione dell'hub e' tra i nodi dello stesso
    remotes: list = field(default_factory=list)  # [("host", porta udp)] di altri siti (Tailscale)
    fed_port: int = 8898                  # TCP tra gli hub dei siti


def new_client(cid: str):
    """client MQTT 5 con paho 2 (touring, Core) e con paho 1.6 (il Pi ha quella di sistema, che
    serve anche a gaia-dmx): le callback usate qui hanno la stessa forma nelle due"""
    if hasattr(mqtt, "CallbackAPIVersion"):
        return mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, client_id=cid, protocol=mqtt.MQTTv5)
    return mqtt.Client(client_id=cid, protocol=mqtt.MQTTv5)


def _failed(rc) -> bool:
    f = getattr(rc, "is_failure", None)
    if f is not None:
        return bool(f)
    return int(getattr(rc, "value", rc)) >= 128 or int(getattr(rc, "value", rc)) in (1, 2, 3, 4, 5)


def say(msg: str) -> None:
    try:
        print(time.strftime("%H:%M:%S"), msg, flush=True)
    except (OSError, ValueError):
        pass


def elect(me: str, prio: int, peers: dict, can_hub: bool = True) -> str:
    """nodo hub tra me e i peer vivi che possono esserlo: priorita' piu' alta, a parita' il nome piu'
    alto. Se nessuno puo' (un Pi da solo, o solo Pi) resto da solo: il mio broker lavora per conto suo"""
    best = (prio, me) if can_hub else None
    for n, p in peers.items():
        if p.get("can_hub", True):
            c = (int(p["prio"]), n)
            best = c if best is None else max(best, c)
    return best[1] if best else me


def via_of(props) -> list:
    for k, v in (getattr(props, "UserProperty", None) or []):
        if k == VIA:
            return [x for x in v.split(",") if x]
    return []


def forward_props(props, path: list) -> Properties:
    """proprieta' per il messaggio inoltrato: le stesse, con gaia-via allungata"""
    out = Properties(PacketTypes.PUBLISH)
    if props is not None:
        for name in ("ContentType", "PayloadFormatIndicator", "ResponseTopic", "CorrelationData", "MessageExpiryInterval"):
            if hasattr(props, name):
                setattr(out, name, getattr(props, name))
        user = [(k, v) for k, v in (getattr(props, "UserProperty", None) or []) if k != VIA]
    else:
        user = []
    out.UserProperty = user + [(VIA, ",".join(path))]
    return out


def _is_mine(ip: str) -> bool:
    if ip.startswith("127."):
        return True
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.bind((ip, 0))
        return True
    except OSError:
        return False


def _is_tailscale(ip: str) -> bool:
    try:
        a, b = (int(x) for x in ip.split(".")[:2])
    except ValueError:
        return False
    return a == 100 and 64 <= b <= 127


def _recvn(sock, n: int) -> bytes:
    buf = b""
    while len(buf) < n:
        part = sock.recv(n - len(buf))
        if not part:
            raise OSError("chiuso")
        buf += part
    return buf


def _send_frame(sock, hdr: dict, payload: bytes = b"") -> None:
    h = json.dumps(hdr).encode()
    sock.sendall(struct.pack("!II", len(h), len(payload)) + h + payload)


def _read_frame(sock):
    hl, pl = struct.unpack("!II", _recvn(sock, 8))
    if hl > (1 << 20) or pl > (64 << 20):
        raise OSError("frame troppo grande")
    return json.loads(_recvn(sock, hl)), _recvn(sock, pl)


class Link:
    """collegamento TCP con il gaia-mesh di un altro sito: frame = due lunghezze di 4 byte,
    intestazione JSON ({t, q, r, v} o {ping}), payload"""

    def __init__(self, sock, remote: str, outgoing: bool, on_frame, on_close):
        self.sock, self.remote, self.outgoing = sock, remote, outgoing
        self.on_frame, self.on_close = on_frame, on_close
        self.wlock = threading.Lock()
        self.alive = True
        sock.settimeout(30)                # i ping arrivano ogni 5 s
        threading.Thread(target=self._read, daemon=True).start()

    def send(self, hdr: dict, payload: bytes = b"") -> None:
        try:
            with self.wlock:
                _send_frame(self.sock, hdr, payload)
        except OSError:
            self.close()

    def _read(self):
        try:
            while self.alive:
                hdr, payload = _read_frame(self.sock)
                if "ping" not in hdr:
                    self.on_frame(self, hdr, payload)
        except (OSError, ValueError, struct.error):
            pass
        self.close()

    def close(self):
        if not self.alive:
            return
        self.alive = False
        try:
            self.sock.close()
        except OSError:
            pass
        self.on_close(self)


def _lan_ips() -> list:
    """indirizzi IPv4 di questa macchina su cui mandare il broadcast (niente loopback ne' Tailscale)"""
    ips = set()
    try:
        for ai in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET):
            ips.add(ai[4][0])
    except OSError:
        pass
    return sorted(ip for ip in ips if not ip.startswith("127.") and not _is_tailscale(ip))


def _ip_towards(peer_ip: str) -> str:
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect((peer_ip, 1))
            return s.getsockname()[0]
    except OSError:
        return "127.0.0.1"


class Side:
    """un client MQTT 5 verso un broker (locale o hub), che si ricollega da solo"""

    def __init__(self, name: str, host: str, port: int, on_message, subscribe: list):
        self.name, self.host, self.port = name, host, port
        self.subscribe = subscribe            # [(topic, SubscribeOptions)]
        self.connected = False
        self.c = new_client(name)
        self.c.on_connect = self._on_connect
        self.c.on_disconnect = self._on_disconnect
        self.c.on_message = on_message
        self.c.reconnect_delay_set(1, 10)
        self.c.connect_async(host, port, keepalive=20)
        self.c.loop_start()

    def _on_connect(self, c, _u, _f, rc, _p=None):
        if _failed(rc):
            return
        self.connected = True
        for t, o in self.subscribe:
            c.subscribe(t, options=o)
        say(f"[{self.name}] collegato a {self.host}:{self.port}")

    def _on_disconnect(self, *_a):
        if self.connected:
            say(f"[{self.name}] scollegato da {self.host}:{self.port}")
        self.connected = False

    def close(self):
        try:
            self.c.disconnect()
        finally:
            self.c.loop_stop()


class Mesh:
    def __init__(self, cfg: Config):
        self.cfg = cfg
        self.peers: dict = {}                 # nodo -> {prio, host, port, seen}
        self.hub = cfg.node
        self.lock = threading.RLock()
        self.up: Side | None = None           # verso l'hub (solo se l'hub non sono io)
        self.counts = {"up": 0, "down": 0, "loop": 0, "fed_in": 0, "fed_out": 0}
        self.stop = threading.Event()
        # fase 4: nodi di altri siti, collegamenti con loro, chi e' il super-hub
        self.rpeers: dict = {}                # nodo -> {prio, host, fed_port, is_hub, can_hub, udp, seen}
        self.links: dict = {}                 # nodo remoto -> Link
        self.fed_target: str | None = None    # super-hub a cui collegarmi (None: lo sono io, o non sono hub)
        self.fed_local: Side | None = None    # client sul broker locale per i collegamenti tra siti
        self.fed_srv = None
        self.local = Side(f"gaia-mesh-{cfg.node}", cfg.mqtt_host, cfg.mqtt_port, self._from_local, [])
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        self.sock.bind((cfg.udp_bind, cfg.udp_port))
        self.sock.settimeout(0.5)

    # ---- inoltro ---------------------------------------------------------------------------
    def _wanted(self, topic: str) -> bool:
        if not any(mqtt.topic_matches_sub(s, topic) for s in self.cfg.topics):
            return False
        return not any(mqtt.topic_matches_sub(s, topic) for s in self.cfg.exclude)

    def _relay(self, msg, to: Side | None, key: str, src: str, dst: str):
        """msg e' sul broker src, va sul broker dst"""
        if to is None or not to.connected or not self._wanted(msg.topic):
            return
        path = via_of(msg.properties)
        if dst in path:
            self.counts["loop"] += 1
            return
        if src not in path:
            path = path + [src]
        to.c.publish(msg.topic, msg.payload, qos=msg.qos, retain=msg.retain, properties=forward_props(msg.properties, path))
        self.counts[key] += 1

    def _from_local(self, _c, _u, msg):
        self._relay(msg, self.up, "up", self.cfg.node, self.hub)

    def _from_hub(self, _c, _u, msg):
        self._relay(msg, self.local, "down", self.hub, self.cfg.node)

    def _opts(self, retained: bool) -> SubscribeOptions:
        # noLocal: un client non riceve quello che ha pubblicato lui (l'inoltro all'altro lato);
        # retainAsPublished: il flag retain arriva com'era; retainHandling 2 = niente retained
        # all'iscrizione (il locale non spinge i suoi vecchi all'hub)
        return SubscribeOptions(qos=1, noLocal=True, retainAsPublished=True, retainHandling=0 if retained else 2)

    def _set_hub(self, hub: str):
        with self.lock:
            if hub == self.hub and (hub == self.cfg.node or self.up is not None):
                return
            old, self.hub = self.hub, hub
            if self.up is not None:
                self.up.close()
                self.up = None
            for t in self.cfg.topics:
                self.local.c.unsubscribe(t)
            self.local.subscribe = []
            if hub != self.cfg.node:
                p = self.peers[hub]
                self.local.subscribe = [(t, self._opts(False)) for t in self.cfg.topics]
                if self.local.connected:
                    for t, o in self.local.subscribe:
                        self.local.c.subscribe(t, options=o)
                self.up = Side(f"gaia-mesh-{self.cfg.node}-up", p["host"], p["port"], self._from_hub,
                               [(t, self._opts(True)) for t in self.cfg.topics])
            say(f"hub: {old} -> {hub}" + ("" if hub == self.cfg.node else f" ({self.peers[hub]['host']}:{self.peers[hub]['port']})"))
        self._publish_state()

    # ---- annunci e beacon --------------------------------------------------------------------
    def _announce_payload(self) -> bytes:
        c = self.cfg
        return MAGIC_MESH + json.dumps({"proto": PROTO, "node": c.node, "prio": c.prio,
                                        "mqtt_port": c.advertise_port or c.mqtt_port, "hub": self.hub,
                                        "can_hub": c.can_hub, "site": c.site, "fed_port": c.fed_port}).encode()

    def _bcast_socks(self) -> list:
        """un socket per interfaccia: su Windows 255.255.255.255 esce da una sola (il touring ne ha 6),
        legato all'indirizzo di ognuna esce da tutte. Si rifanno ogni 30 s (reti che cambiano)."""
        now = time.monotonic()
        if now - getattr(self, "_bc_at", -1e9) < 30:
            return self._bc
        for s in getattr(self, "_bc", []):
            s.close()
        self._bc, self._bc_at = [], now
        for ip in _lan_ips():
            try:
                s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
                s.bind((ip, 0))
                self._bc.append(s)
            except OSError:
                pass
        return self._bc

    def _announce_loop(self):
        while not self.stop.is_set():
            data = self._announce_payload()
            with self.lock:
                remote = {p["udp"] for p in self.rpeers.values()}
            for t in set(self.cfg.peers) | set(self.cfg.remotes) | remote:
                try:
                    self.sock.sendto(data, t)
                except OSError:
                    pass
            if self.cfg.broadcast:
                socks = self._bcast_socks() or [self.sock]
                for s in socks:
                    try:
                        s.sendto(data, ("255.255.255.255", self.cfg.udp_port))
                    except OSError:
                        pass
            self._expire()
            self.stop.wait(self.cfg.interval)

    def _expire(self):
        now = time.monotonic()
        with self.lock:
            gone = [n for n, p in self.peers.items() if now - p["seen"] > self.cfg.ttl]
            for n in gone:
                say(f"peer uscito: {n}")
                del self.peers[n]
            for n in [n for n, p in self.rpeers.items() if now - p["seen"] > self.cfg.ttl]:
                say(f"nodo remoto uscito: {n}")
                del self.rpeers[n]
            self._set_hub(elect(self.cfg.node, self.cfg.prio, self.peers, self.cfg.can_hub))
            self._fed_update()

    def _beacon_reply(self, addr) -> bytes:
        c = self.cfg
        host = c.local_host if _is_mine(addr[0]) else _ip_towards(addr[0])
        r = {"service": "gaia-core", "proto": PROTO, "mqtt_host": host, "mqtt_port": c.advertise_port or c.mqtt_port,
             "hostname": socket.gethostname(), "node": c.node, "prio": c.prio, "hub": self.hub}
        if c.admin_port:
            r["admin_port"] = c.admin_port
        return json.dumps(r).encode()

    def _udp_loop(self):
        while not self.stop.is_set():
            try:
                data, addr = self.sock.recvfrom(2048)
            except socket.timeout:
                continue
            except OSError:
                if self.stop.is_set():
                    return
                continue
            if data.startswith(MAGIC_DISCOVER):
                # chi non puo' essere hub (Pi: broker solo in locale) non si offre ai device
                if not self.cfg.can_hub:
                    continue
                try:
                    self.sock.sendto(self._beacon_reply(addr), addr)
                except OSError:
                    pass
            elif data.startswith(MAGIC_MESH):
                try:
                    m = json.loads(data[len(MAGIC_MESH):])
                    n = str(m["node"])
                except (ValueError, KeyError, TypeError):
                    continue
                if n == self.cfg.node:
                    continue
                # dalla stessa macchina (prove, piu' broker su un PC) il broker si raggiunge in locale
                host = "127.0.0.1" if _is_mine(addr[0]) else addr[0]
                site = str(m.get("site", "lan"))
                if site != self.cfg.site or _is_tailscale(addr[0]):
                    self._remote_announce(n, m, host, addr)
                    continue
                with self.lock:
                    self.rpeers.pop(n, None)          # sentito in LAN: vale la LAN
                    new = n not in self.peers
                    self.peers[n] = {"prio": int(m.get("prio", 0)), "host": host, "port": int(m.get("mqtt_port", 1883)),
                                     "can_hub": m.get("can_hub", True) is not False, "seen": time.monotonic()}
                    if new:
                        say(f"peer: {n} prio {m.get('prio')} su {host}:{m.get('mqtt_port')}")
                        self._set_hub(elect(self.cfg.node, self.cfg.prio, self.peers, self.cfg.can_hub))

    def _publish_state(self):
        if not self.local.connected:
            return
        with self.lock:
            st = {"node": self.cfg.node, "prio": self.cfg.prio, "hub": self.hub, "role": "hub" if self.hub == self.cfg.node else "leaf",
                  "up": bool(self.up and self.up.connected), "peers": sorted(self.peers), "counts": dict(self.counts), "ts": int(time.time() * 1000),
                  "site": self.cfg.site, "remotes": sorted(self.rpeers), "fed": {"target": self.fed_target, "links": sorted(self.links)}}
        topic, data = f"gaia/mesh/{self.cfg.node}/state", json.dumps(st)
        self.local.c.publish(topic, data, qos=0, retain=True)
        # l'inoltro non vede quello che pubblica il client locale stesso (noLocal): all'hub va diretto
        up = self.up
        if up is not None and up.connected:
            up.c.publish(topic, data, qos=0, retain=True, properties=forward_props(None, [self.cfg.node]))

    # ---- siti (fase 4) ------------------------------------------------------------------------
    def _remote_announce(self, n: str, m: dict, host: str, addr):
        with self.lock:
            if n in self.peers:                   # e' anche in LAN: vale quella
                return
            new = n not in self.rpeers
            self.rpeers[n] = {"prio": int(m.get("prio", 0)), "host": host, "fed_port": int(m.get("fed_port", 8898)),
                              "is_hub": m.get("hub") == n, "can_hub": m.get("can_hub", True) is not False,
                              "site": str(m.get("site", "lan")), "udp": (addr[0], addr[1]), "seen": time.monotonic()}
            if new:
                say(f"nodo remoto: {n} (sito {m.get('site', 'lan')}, prio {m.get('prio')}) su {host}")
                self._fed_update()

    def _fed_update(self):
        """se sono l'hub del mio sito: chi e' il super-hub tra gli hub dei siti, e collegamento verso di lui"""
        with self.lock:
            if self.hub != self.cfg.node or not self.cfg.can_hub:
                target = None
                for link in list(self.links.values()):
                    link.close()
                if self.fed_local is not None:
                    self.fed_local.close()
                    self.fed_local = None
            else:
                if self.fed_local is None:
                    self.fed_local = Side(f"gaia-mesh-{self.cfg.node}-fed", self.cfg.mqtt_host, self.cfg.mqtt_port, self._fed_out,
                                          [(t, self._opts(False)) for t in self.cfg.topics])
                cands = {n: p for n, p in self.rpeers.items() if p["is_hub"] and p["can_hub"] and n not in self.peers}
                sh = elect(self.cfg.node, self.cfg.prio, cands, True)
                target = None if sh == self.cfg.node else sh
                for link in list(self.links.values()):
                    if link.outgoing and link.remote != target:
                        link.close()
            if target != self.fed_target:
                say(f"super-hub: {target or ('io' if self.hub == self.cfg.node else '-')}")
            self.fed_target = target

    def _fed_add(self, link: Link):
        with self.lock:
            old = self.links.get(link.remote)
            self.links[link.remote] = link
        if old is not None and old is not link:
            old.on_close = lambda _l: None
            old.close()
        say(f"collegato al sito di {link.remote} ({'in uscita' if link.outgoing else 'in entrata'})")

    def _fed_gone(self, link: Link):
        with self.lock:
            if self.links.get(link.remote) is link:
                del self.links[link.remote]
                say(f"scollegato dal sito di {link.remote}")

    def _hello(self, sock) -> str:
        sock.settimeout(5)
        _send_frame(sock, {"hello": self.cfg.node, "site": self.cfg.site, "proto": PROTO})
        hdr, _ = _read_frame(sock)
        n = str(hdr.get("hello", ""))
        if not n or n == self.cfg.node:
            raise OSError("saluto non valido")
        return n

    def _fed_server(self):
        srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            srv.bind((self.cfg.udp_bind, self.cfg.fed_port))
        except OSError as e:
            say(f"porta {self.cfg.fed_port} occupata ({e}): niente collegamenti in entrata tra siti")
            return
        srv.listen(8)
        srv.settimeout(1.0)
        self.fed_srv = srv
        while not self.stop.is_set():
            try:
                conn, _addr = srv.accept()
            except socket.timeout:
                continue
            except OSError:
                return
            def welcome(c=conn):
                try:
                    n = self._hello(c)
                except (OSError, ValueError, struct.error):
                    c.close()
                    return
                self._fed_add(Link(c, n, False, self._fed_in, self._fed_gone))
            threading.Thread(target=welcome, daemon=True).start()

    def _fed_client(self):
        while not self.stop.wait(3.0):
            with self.lock:
                tgt = self.fed_target
                p = self.rpeers.get(tgt) if tgt else None
                have = tgt in self.links
            if not p or have:
                continue
            try:
                c = socket.create_connection((p["host"], p["fed_port"]), timeout=5)
                n = self._hello(c)
                if n != tgt:
                    raise OSError(f"risponde {n}, non {tgt}")
            except (OSError, ValueError, struct.error) as e:
                say(f"super-hub {tgt} non raggiungibile su {p['host']}:{p['fed_port']} ({e})")
                continue
            self._fed_add(Link(c, n, True, self._fed_in, self._fed_gone))

    def _fed_ping(self):
        while not self.stop.wait(5.0):
            for link in list(self.links.values()):
                link.send({"ping": 1})

    def _fed_send(self, topic, payload, qos, retain, path, skip=None):
        for link in list(self.links.values()):
            if link is skip:
                continue
            if link.remote in path:
                self.counts["loop"] += 1
                continue
            link.send({"t": topic, "q": qos, "r": retain, "v": path}, payload)
            self.counts["fed_out"] += 1

    def _fed_out(self, _c, _u, msg):
        """dal broker del mio sito agli altri siti"""
        if not self.links or not self._wanted(msg.topic):
            return
        path = via_of(msg.properties)
        if self.cfg.node not in path:
            path = path + [self.cfg.node]
        self._fed_send(msg.topic, msg.payload, msg.qos, msg.retain, path)

    def _fed_in(self, link: Link, hdr: dict, payload: bytes):
        """da un altro sito: nel broker del mio sito e, se sono il super-hub, agli altri siti"""
        topic = hdr.get("t")
        if not isinstance(topic, str) or not self._wanted(topic):
            return
        path = [str(x) for x in hdr.get("v", [])]
        if self.cfg.node in path:
            self.counts["loop"] += 1
            return
        qos, retain = int(hdr.get("q", 0)), bool(hdr.get("r", False))
        fl = self.fed_local
        if fl is not None and fl.connected:
            fl.c.publish(topic, payload, qos=qos, retain=retain, properties=forward_props(None, path))
            self.counts["fed_in"] += 1
        # il client che l'ha appena pubblicato non lo rivede (noLocal): agli altri siti va da qui
        self._fed_send(topic, payload, qos, retain, path + [self.cfg.node], skip=link)

    def _state_loop(self):
        while not self.stop.wait(5.0):
            self._publish_state()

    def run(self):
        c = self.cfg
        say(f"gaia-mesh {c.node} prio {c.prio}: broker {c.mqtt_host}:{c.mqtt_port}, udp {c.udp_bind}:{c.udp_port}, "
            f"peer {c.peers or '-'}, broadcast {'si' if c.broadcast else 'no'}, sito {c.site}, remoti {c.remotes or '-'}")
        loops = [self._udp_loop, self._announce_loop, self._state_loop, self._fed_client, self._fed_ping]
        if c.can_hub:
            loops.append(self._fed_server)
        for f in loops:
            threading.Thread(target=f, daemon=True).start()
        try:
            while not self.stop.wait(1.0):
                pass
        except KeyboardInterrupt:
            pass
        self.close()

    def close(self):
        self.stop.set()
        for link in list(self.links.values()):
            link.close()
        if self.fed_srv is not None:
            self.fed_srv.close()
        if self.fed_local is not None:
            self.fed_local.close()
        if self.up is not None:
            self.up.close()
        self.local.close()
        self.sock.close()


def _hostport(s: str, port: int) -> tuple:
    h, _, p = s.rpartition(":")
    return (h, int(p)) if h else (s, port)


def load_config(argv=None) -> Config:
    ap = argparse.ArgumentParser(description="gaia-mesh: i broker MQTT di Gaia in uno solo")
    ap.add_argument("--config")
    ap.add_argument("--node")
    ap.add_argument("--prio", type=int)
    ap.add_argument("--mqtt", help="host:porta del broker locale")
    ap.add_argument("--advertise-port", type=int)
    ap.add_argument("--udp-port", type=int)
    ap.add_argument("--udp-bind")
    ap.add_argument("--peer", action="append", default=None, help="host:porta udp di un altro gaia-mesh")
    ap.add_argument("--no-broadcast", action="store_true")
    ap.add_argument("--admin-port", type=int)
    ap.add_argument("--no-hub", action="store_true", help="mai hub (broker che ascolta solo in locale)")
    ap.add_argument("--site", help="nome del sito (l'hub si elegge tra i nodi dello stesso sito)")
    ap.add_argument("--remote", action="append", default=None, help="host[:porta udp] di un gaia-mesh di un altro sito")
    ap.add_argument("--fed-port", type=int, help="porta TCP tra gli hub dei siti (8898)")
    a = ap.parse_args(argv)
    cfg = Config()
    raw: dict = {}
    if a.config:
        with open(a.config, encoding="utf-8") as f:
            raw = json.load(f)
    env = os.environ
    def pick(key, arg, envk, conv=str):
        if arg is not None:
            return arg
        if envk in env:
            return conv(env[envk])
        return raw.get(key)
    v = pick("node", a.node, "GAIA_MESH_NODE")
    if v: cfg.node = v
    v = pick("prio", a.prio, "GAIA_MESH_PRIO", int)
    if v is not None: cfg.prio = int(v)
    v = pick("mqtt", a.mqtt, "GAIA_MESH_MQTT")
    if v: cfg.mqtt_host, cfg.mqtt_port = _hostport(v, 1883)
    v = pick("advertise_port", a.advertise_port, "GAIA_MESH_ADVERTISE_PORT", int)
    if v: cfg.advertise_port = int(v)
    v = pick("udp_port", a.udp_port, "GAIA_MESH_UDP_PORT", int)
    if v: cfg.udp_port = int(v)
    v = pick("udp_bind", a.udp_bind, "GAIA_MESH_UDP_BIND")
    if v: cfg.udp_bind = v
    v = pick("admin_port", a.admin_port, "GAIA_MESH_ADMIN_PORT", int)
    if v: cfg.admin_port = int(v)
    peers = a.peer if a.peer is not None else (env["GAIA_MESH_PEERS"].split(",") if env.get("GAIA_MESH_PEERS") else raw.get("peers", []))
    cfg.peers = [_hostport(p.strip(), cfg.udp_port) for p in peers if p.strip()]
    v = pick("site", a.site, "GAIA_MESH_SITE")
    if v: cfg.site = v
    v = pick("fed_port", a.fed_port, "GAIA_MESH_FED_PORT", int)
    if v: cfg.fed_port = int(v)
    rem = a.remote if a.remote is not None else (env["GAIA_MESH_REMOTES"].split(",") if env.get("GAIA_MESH_REMOTES") else raw.get("remotes", []))
    cfg.remotes = [_hostport(x.strip(), cfg.udp_port) for x in rem if x.strip()]
    if a.no_broadcast or env.get("GAIA_MESH_BROADCAST") == "0" or raw.get("broadcast") is False:
        cfg.broadcast = False
    if a.no_hub or env.get("GAIA_MESH_HUB") == "0" or raw.get("can_hub") is False:
        cfg.can_hub = False
    for key, envk in (("topics", "GAIA_MESH_TOPICS"), ("exclude", "GAIA_MESH_EXCLUDE")):
        v = env[envk].split(",") if envk in env else raw.get(key)
        if v is not None:
            setattr(cfg, key, [x.strip() for x in v if x.strip()])
    return cfg


if __name__ == "__main__":
    Mesh(load_config(sys.argv[1:])).run()
