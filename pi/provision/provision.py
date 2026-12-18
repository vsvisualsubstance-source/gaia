#!/usr/bin/env python3
"""
GAIA Provisioning WiFi — livello 2 (docs/provisioning-wifi.md)

Daemon che porta un Pi "vergine" (o che ha perso la rete) in rete:

  BOOT ──► online? ──sì──► idle (ricontrolla ogni CHECK_S)
             │no (per più di OFFLINE_GRACE_S)
             ▼
        AP MODE  "Gaia-Setup-XXXX" (nmcli hotspot, WPA2)
        + captive portal HTTP :80 su 10.42.0.1
             │ submit (ssid, psk, stanza)
             ▼
        teardown AP → nmcli device wifi connect
             ├─ ok  → torna idle (l'agent farà discovery+provision)
             └─ fail → riaccende AP, portale mostra l'errore

Ogni AP_RETRY_S l'AP viene comunque abbassato per RETRY_WINDOW_S per
lasciare che NetworkManager ritenti l'autoconnect alle reti note (caso
"il router era solo spento").

Il portale è anche il MENU STANDALONE (2026-07-16, "modalità bosco"):
quando il Pi è isolato (installazione artistica, nessun Core) la stessa
pagina — dal telefono via hotspot o dal touchscreen (kiosk →
http://localhost/) — permette di accendere/spegnere i servizi gaia-*,
regolare il volume e riavviare. I toggle passano da systemctl (siamo
root) e persistono in agent/device.json, così l'agent riporta tutto
allo stesso stato al prossimo boot anche senza rete.

Gira come root (nmcli + porta 80). Config via env / EnvironmentFile
/etc/gaia/provision.conf:
  AP_IFACE=wlan0  AP_PASSWORD=gaiasetup  PORTAL_PORT=80
  CHECK_S=30  OFFLINE_GRACE_S=60  AP_RETRY_S=600  RETRY_WINDOW_S=60
  GAIA_PROVISION_FORCE_AP=1   ← solo test: AP subito, ignora lo stato rete
"""
import ipaddress
import json
import os
import pwd
import re
import socket
import subprocess
import threading
import time
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler
from urllib.parse import urlparse

# ── Config ────────────────────────────────────────────────────────────
AP_IFACE        = os.getenv("AP_IFACE", "wlan0")
AP_PASSWORD     = os.getenv("AP_PASSWORD", "gaiasetup")     # WPA2, min 8 char
PORTAL_PORT     = int(os.getenv("PORTAL_PORT", "80"))
CHECK_S         = int(os.getenv("CHECK_S", "30"))
OFFLINE_GRACE_S = int(os.getenv("OFFLINE_GRACE_S", "60"))  # 2026-08-11: era 180
AP_RETRY_S      = int(os.getenv("AP_RETRY_S", "600"))
RETRY_WINDOW_S  = int(os.getenv("RETRY_WINDOW_S", "60"))
FORCE_AP        = os.getenv("GAIA_PROVISION_FORCE_AP", "0") == "1"

AP_CON_NAME = "gaia-setup"          # nome profilo NM dell'hotspot

_DIR        = os.path.dirname(os.path.abspath(__file__))
_GAIA_ROOT  = os.path.dirname(_DIR)
DEVICE_JSON = os.path.join(_GAIA_ROOT, "agent", "device.json")

# ── Stato condiviso col portale ───────────────────────────────────────
_state = {
    "mode":       "starting",   # starting | idle | ap | connecting
    "last_error": None,
    "ssids":      [],           # scan pre-AP: [{ssid, signal, security}]
    "submitted":  None,         # credenziali in attesa di essere provate
}
_state_lock = threading.Lock()


def log(msg: str):
    print(f"[Provision] {msg}", flush=True)


# ── nmcli helpers ─────────────────────────────────────────────────────
def _nmcli(*args, timeout=30) -> subprocess.CompletedProcess:
    return subprocess.run(["nmcli", *args], capture_output=True, text=True, timeout=timeout)


def _device_id_suffix() -> str:
    for iface in ("eth0", AP_IFACE):
        p = f"/sys/class/net/{iface}/address"
        if os.path.exists(p):
            return open(p).read().strip().replace(":", "")[-4:].upper()
    return "0000"


AP_SSID = f"Gaia-Setup-{_device_id_suffix()}"


def _dmx_artnet_network():
    """Rete Art-Net isolata (CIDR) se gaia-dmx è configurato su questo Pi
    -- vedi pi/dmx/dmx.conf.example, DMX_ETH_ADDRESS. Nessuna rotta verso
    Gaia/internet per costruzione (nodo DMX puro, spesso senza DHCP): un
    eth0 con QUESTO indirizzo non deve mai contare come "online" per il
    captive portal, altrimenti lo hotspot di soccorso non scatta più
    quando il WiFi vero cade, anche se l'unica rete rimasta è quella
    isolata del DMX. Trovato dal vivo 2026-10-09 (test esplicito
    dell'utente: WiFi staccato, hotspot mai apparso)."""
    try:
        with open("/etc/gaia/dmx.conf") as f:
            for line in f:
                line = line.strip()
                if line.startswith("DMX_ETH_ADDRESS="):
                    val = line.split("=", 1)[1].strip()
                    return ipaddress.ip_network(val, strict=False) if val else None
    except (OSError, ValueError):
        pass
    return None


def is_online() -> bool:
    """Online = un device ethernet/wifi attivo con IPv4, che non sia il
    nostro hotspot NÉ la rete Art-Net isolata del DMX (vedi
    _dmx_artnet_network). (Non richiede internet: basta la LAN, Gaia è
    locale.)"""
    artnet_net = _dmx_artnet_network()
    r = _nmcli("-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device", "status")
    for line in r.stdout.splitlines():
        parts = line.split(":")
        if len(parts) < 4:
            continue
        dev, typ, st, con = parts[0], parts[1], parts[2], parts[3]
        if typ not in ("ethernet", "wifi") or con == AP_CON_NAME:
            continue
        if not (st.startswith("connected") or st.startswith("collegato")):
            continue
        ip = _nmcli("-t", "-f", "IP4.ADDRESS", "device", "show", dev)
        m = re.search(r"IP4\.ADDRESS\[\d+\]:(\S+)", ip.stdout)
        if not m:
            continue
        if artnet_net is not None:
            try:
                if ipaddress.ip_interface(m.group(1)).ip in artnet_net:
                    continue   # solo la rete isolata del DMX, non conta come "online"
            except ValueError:
                pass
        return True
    return False


def scan_wifi() -> list[dict]:
    """Scan reti visibili (da fare PRIMA di accendere l'AP: in AP mode
    lo scan è inaffidabile). Deduplica per SSID tenendo il segnale max."""
    _nmcli("device", "wifi", "rescan", timeout=20)
    time.sleep(3)
    r = _nmcli("-t", "-f", "SSID,SIGNAL,SECURITY", "device", "wifi", "list")
    best: dict[str, dict] = {}
    for line in r.stdout.splitlines():
        m = re.match(r"^(.*):(\d+):(.*)$", line)
        if not m or not m.group(1):
            continue
        ssid, sig, sec = m.group(1), int(m.group(2)), m.group(3)
        if ssid == AP_SSID:
            continue
        if ssid not in best or sig > best[ssid]["signal"]:
            best[ssid] = {"ssid": ssid, "signal": sig, "security": sec or "open"}
    return sorted(best.values(), key=lambda x: -x["signal"])


def ap_up() -> bool:
    log(f"Accendo AP {AP_SSID} su {AP_IFACE}")
    _nmcli("connection", "delete", AP_CON_NAME)   # pulizia profilo precedente
    r = _nmcli("device", "wifi", "hotspot",
               "ifname", AP_IFACE, "con-name", AP_CON_NAME,
               "ssid", AP_SSID, "band", "bg", "password", AP_PASSWORD,
               timeout=45)
    if r.returncode != 0:
        log(f"Hotspot FALLITO: {r.stderr.strip()[:200]}")
        return False
    return True


def ap_down():
    log("Spengo AP")
    _nmcli("connection", "down", AP_CON_NAME)
    _nmcli("connection", "delete", AP_CON_NAME)


def try_connect(ssid: str, psk: str) -> tuple[bool, str]:
    """Prova a connettersi alla rete indicata. Ritorna (ok, errore)."""
    log(f"Provo connessione a '{ssid}'")
    _nmcli("device", "wifi", "rescan", timeout=20)
    time.sleep(3)
    args = ["device", "wifi", "connect", ssid, "ifname", AP_IFACE]
    if psk:
        args += ["password", psk]
    r = _nmcli(*args, timeout=75)
    if r.returncode == 0 and "successfully" in (r.stdout + r.stderr).lower() or r.returncode == 0:
        log(f"Connesso a '{ssid}'")
        return True, ""
    err = (r.stderr or r.stdout).strip()[:200]
    log(f"Connessione fallita: {err}")
    # Profilo fallito: rimuovilo per non lasciare autoconnect rotti
    _nmcli("connection", "delete", ssid)
    return False, err


def save_stanza(stanza: str):
    """Merge della stanza in agent/device.json (l'agent la usa al prossimo
    avvio; se già in rete, l'assegnazione passa comunque dal provision)."""
    if not stanza:
        return
    try:
        cfg = {}
        if os.path.exists(DEVICE_JSON):
            cfg = json.load(open(DEVICE_JSON))
        cfg["stanza"] = stanza
        with open(DEVICE_JSON, "w") as f:
            json.dump(cfg, f, indent=2)
        log(f"Stanza salvata in device.json: {stanza}")
    except Exception as e:
        log(f"Errore salvataggio stanza (ignoro): {e}")


# ── Servizi standalone (menu nel portale) ─────────────────────────────
GAIA_SERVICES = [
    ("camera",      "📷", "Camera — serve la pagina web camere"),
    ("herbarium",   "🌿", "Herbarium — le piante suonano"),
    ("mediaplayer", "🎵", "Media player"),
    ("screen",      "✴️", "Sigillo asemico (display)"),
    ("kiosk",       "🖥️", "Welcome kiosk (display)"),
    ("voice",       "🎤", "Voce — wakeword e TTS"),
    ("yolo",        "👁️", "Visione YOLO"),
    ("mediapipe",   "🖐️", "MediaPipe — gesti e pose"),
    ("livestream",  "📡", "LiveStream — trasmetti la stanza"),
    ("dmx",         "💡", "DMX — luci via Art-Net"),
]
_SVC_NAMES       = {s[0] for s in GAIA_SERVICES}
SVC_CONFLICTS    = {"screen": "kiosk", "kiosk": "screen"}  # Conflicts= reciproco nei .service
CAMERA_CONSUMERS = ("yolo", "mediapipe", "kiosk")          # chi la richiede come dipendenza (mai auto-stop, vedi agent.py)

# Preset del motore musicale Herbarium — stessi nomi/etichette di
# web/admin.html (HERB_PRESETS) e chiavi di herbarium/music_engine.py
# (PRESETS), duplicati qui per lo stesso motivo di camera_client.py/ota.py
# (docs/pi/CLAUDE.md): il portale deve restare autonomo, senza dipendere da
# un file condiviso raggiungibile solo con Core in rete.
HERB_PRESETS = [
    ("pentatonica_calma", "Pentatonica calma"),
    ("accordi_maggiori",  "Accordi maggiori"),
    ("drone_modale",      "Drone modale"),
    ("arpeggio_arioso",   "Arpeggio arioso"),
    ("blues_notturno",    "Blues notturno"),
    ("cromatico_libero",  "Cromatico libero"),
    ("ambient_profondo",    "Ambient profondo"),
    ("ambient_cristallino", "Ambient cristallino"),
    ("ambient_notturno",    "Ambient notturno"),
    ("ambient_respiro",     "Ambient respiro"),
    ("ambient_alba",        "Ambient alba"),
    ("melodico_cantabile",  "Melodico cantabile"),
    ("drone_infinito",      "Drone infinito"),
    ("arabeggiante",        "Arabeggiante"),
]
_HERB_PRESET_NAMES = {k for k, _ in HERB_PRESETS}
HERBARIUM_CONF = "/etc/gaia/herbarium.conf"


def _read_herbarium_conf() -> dict:
    cfg = {}
    if os.path.exists(HERBARIUM_CONF):
        with open(HERBARIUM_CONF) as f:
            for line in f:
                line = line.strip()
                if line and not line.startswith("#") and "=" in line:
                    k, v = line.split("=", 1)
                    cfg[k.strip()] = v.strip()
    return cfg


def get_herb_preset() -> str:
    return _read_herbarium_conf().get("HERBARIUM_ENGINE_PRESET", "pentatonica_calma")


def set_herb_preset(name: str) -> tuple[bool, str]:
    """Scrive HERBARIUM_ENGINE_PRESET in herbarium.conf (EnvironmentFile del
    servizio) e riavvia gaia-herbarium se già attivo, per applicarlo subito
    invece che al prossimo boot — nessuna dipendenza da MQTT/Core."""
    if name not in _HERB_PRESET_NAMES:
        return False, "preset non valido"
    cfg = _read_herbarium_conf()
    cfg["HERBARIUM_ENGINE_PRESET"] = name
    try:
        with open(HERBARIUM_CONF, "w") as f:
            for k, v in cfg.items():
                f.write(f"{k}={v}\n")
    except OSError as e:
        return False, str(e)
    log(f"Preset Herbarium impostato: {name}")
    if _svc_active("herbarium"):
        _systemctl("restart", "gaia-herbarium")
    return True, ""


def get_drum_volume() -> int:
    try:
        return int(_read_herbarium_conf().get("HERBARIUM_DRUM_VOLUME", "100"))
    except ValueError:
        return 100


def set_drum_volume(value: int) -> tuple[bool, str]:
    """Stesso principio di set_herb_preset: scrive HERBARIUM_DRUM_VOLUME in
    herbarium.conf e riavvia gaia-herbarium se già attivo."""
    value = max(0, min(100, value))
    cfg = _read_herbarium_conf()
    cfg["HERBARIUM_DRUM_VOLUME"] = str(value)
    try:
        with open(HERBARIUM_CONF, "w") as f:
            for k, v in cfg.items():
                f.write(f"{k}={v}\n")
    except OSError as e:
        return False, str(e)
    log(f"Volume batteria Herbarium impostato: {value}%")
    if _svc_active("herbarium"):
        _systemctl("restart", "gaia-herbarium")
    return True, ""


LIVESTREAM_CONF = "/etc/gaia/livestream.conf"


def _read_livestream_conf() -> dict:
    cfg = {}
    if os.path.exists(LIVESTREAM_CONF):
        with open(LIVESTREAM_CONF) as f:
            for line in f:
                line = line.strip()
                if line and not line.startswith("#") and "=" in line:
                    k, v = line.split("=", 1)
                    cfg[k.strip()] = v.strip()
    return cfg


def get_livestream_source() -> str:
    return _read_livestream_conf().get("LIVESTREAM_SOURCE", "mic")


def set_livestream_source(source: str) -> tuple[bool, str]:
    """Stesso principio di set_herb_preset: scrive LIVESTREAM_SOURCE in
    livestream.conf e riavvia gaia-livestream se già attivo."""
    if source not in ("mic", "library"):
        return False, "sorgente non valida"
    cfg = _read_livestream_conf()
    cfg["LIVESTREAM_SOURCE"] = source
    try:
        with open(LIVESTREAM_CONF, "w") as f:
            for k, v in cfg.items():
                f.write(f"{k}={v}\n")
    except OSError as e:
        return False, str(e)
    log(f"Sorgente LiveStream impostata: {source}")
    if _svc_active("livestream"):
        _systemctl("restart", "gaia-livestream")
    return True, ""


def get_stream_url() -> str:
    """URL dello stream icecast locale — costruito dall'IP che questo Pi usa
    davvero in questo momento (AP mode 10.42.0.1, o l'IP di LAN una volta
    connesso), non hardcodato."""
    mount = _read_livestream_conf().get("LIVESTREAM_MOUNT", "stream.ogg")
    port = _read_livestream_conf().get("ICECAST_PORT", "8000")
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("8.8.8.8", 80))
        ip = s.getsockname()[0]
        s.close()
    except OSError:
        ip = "127.0.0.1"
    return f"http://{ip}:{port}/{mount}"


def _systemctl(*args) -> subprocess.CompletedProcess:
    return subprocess.run(["systemctl", *args], capture_output=True, text=True, timeout=60)


def _svc_active(name: str) -> bool:
    return _systemctl("is-active", f"gaia-{name}").stdout.strip() == "active"


def _load_device_cfg() -> dict:
    try:
        return json.load(open(DEVICE_JSON))
    except (OSError, ValueError):
        return {}


def _save_device_cfg(cfg: dict):
    try:
        st = os.stat(DEVICE_JSON) if os.path.exists(DEVICE_JSON) else os.stat(_GAIA_ROOT)
        with open(DEVICE_JSON, "w") as f:
            json.dump(cfg, f, indent=2)
        os.chown(DEVICE_JSON, st.st_uid, st.st_gid)  # il portale è root: il file resta dell'utente
    except OSError as e:
        log(f"Errore salvataggio device.json (ignoro): {e}")


def _ensure_camera(cfg: dict):
    """Se un consumer (yolo/mediapipe/kiosk) sta per partire, assicura che
    gaia-camera sia già attiva. Solo one-way: non la ferma mai in automatico —
    la camera è un servizio base indipendente (serve anche da sola web/cameras.html),
    esattamente come in agent.py. Serve perché qui bypassiamo l'agent (che
    gestisce le dipendenze solo sui comandi MQTT — e nel bosco MQTT non c'è)."""
    if not _svc_active("camera"):
        _systemctl("start", "gaia-camera")
    cfg.setdefault("services", {}).setdefault("camera", {})["enabled"] = True


# ── Profilo eth0 — DMX (Art-Net) vs normale (DHCP) ─────────────────────
# Copia gemella di _dmx_eth_address/_eth_connection_name/_set_eth_profile
# in pi/agent/agent.py (stessa convenzione di duplicazione di ota.py fra i
# moduli Pi, vedi pi/CLAUDE.md): quella logica girava SOLO lì (hook in
# enable_service/disable_service), ma il toggle "dmx" del portale qui
# sotto fa systemctl start/stop direttamente, bypassandola -- trovato dal
# vivo 2026-10-15 (Pi Ingresso: spegnendo dmx da MQTT/Admin eth0 torna a
# DHCP correttamente, ma il toggle del portale lascia la rete dov'era).
def _dmx_conf_value(key: str) -> str:
    path = "/etc/gaia/dmx.conf"
    if not os.path.exists(path):
        return ""
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line.startswith(f"{key}="):
                return line.split("=", 1)[1].strip()
    return ""


def _dmx_eth_address() -> str:
    return _dmx_conf_value("DMX_ETH_ADDRESS")


def _set_dmx_conf_value(key: str, value: str):
    """Scrive/aggiorna una riga key=value in /etc/gaia/dmx.conf,
    preservando il resto del file (commenti, altre chiavi) -- stesso
    file letto da _dmx_conf_value, pi/dmx/main.py e pi/agent/agent.py."""
    path = "/etc/gaia/dmx.conf"
    try:
        lines = []
        found = False
        if os.path.exists(path):
            with open(path) as f:
                for line in f:
                    if line.strip().startswith(f"{key}="):
                        lines.append(f"{key}={value}\n")
                        found = True
                    else:
                        lines.append(line)
        if not found:
            lines.append(f"{key}={value}\n")
        with open(path, "w") as f:
            f.writelines(lines)
    except OSError as e:
        log(f"_set_dmx_conf_value({key!r}): errore ({e})")


def _list_eth_devices() -> list[dict]:
    """Porte Ethernet fisiche presenti su questo Pi (es. eth0 + un secondo
    NIC USB per il DMX, caso reale 2026-10-15 su Pi Ingresso) con l'IP
    attuale se presente -- per poter scegliere a mano dal portale quale
    usare per il DMX se quella di default non funziona."""
    devices = []
    try:
        r = subprocess.run(["nmcli", "-t", "-f", "DEVICE,TYPE", "device", "status"],
                            capture_output=True, text=True, timeout=10)
        for line in r.stdout.splitlines():
            if ":" not in line:
                continue
            dev, dtype = line.rsplit(":", 1)
            if dtype != "ethernet":
                continue
            ip = ""
            try:
                rr = subprocess.run(["nmcli", "-g", "IP4.ADDRESS", "device", "show", dev],
                                     capture_output=True, text=True, timeout=10)
                ip = rr.stdout.strip().splitlines()[0] if rr.stdout.strip() else ""
            except Exception:
                pass
            devices.append({"device": dev, "ip": ip})
    except Exception as e:
        log(f"_list_eth_devices: errore ({e})")
    return devices


def _dmx_eth_info() -> dict:
    return {"devices": _list_eth_devices(), "selected": _dmx_conf_value("DMX_ETH_IFACE")}


def _eth_connection_name() -> str:
    # DMX_ETH_IFACE (es. 'eth1', secondo NIC dedicato al DMX) sceglie il
    # device esatto quando ce n'è più di uno Ethernet -- senza, "la prima
    # trovata" da nmcli è un indovinello che con due porte potrebbe
    # azzeccare quella sbagliata. Il campo DEVICE di `connection show`
    # (senza --active) è vuoto per un profilo non attivo in quel momento
    # (es. rete Art-Net senza DHCP, NetworkManager lo lascia
    # 'disconnesso' dopo il tentativo fallito) -- si usa invece il campo
    # statico `connection.interface-name`, sempre pinnato al device.
    # Vedi pi/agent/agent.py per i dettagli, stessa logica duplicata qui.
    iface = _dmx_conf_value("DMX_ETH_IFACE")
    try:
        r = subprocess.run(["nmcli", "-t", "-f", "NAME,TYPE", "connection", "show"],
                            capture_output=True, text=True, timeout=10)
        candidates = []
        for line in r.stdout.splitlines():
            if ":" not in line:
                continue
            name, ctype = line.rsplit(":", 1)
            if ctype == "802-3-ethernet":
                candidates.append(name)
        if not iface:
            return candidates[0] if candidates else ""
        for name in candidates:
            rr = subprocess.run(["nmcli", "-t", "-f", "connection.interface-name", "connection", "show", name],
                                 capture_output=True, text=True, timeout=10)
            if rr.stdout.strip().split(":", 1)[-1] == iface:
                return name
        log(f"_eth_connection_name: DMX_ETH_IFACE={iface!r} non trovato tra le connessioni Ethernet")
    except Exception as e:
        log(f"_eth_connection_name: errore ({e})")
    return ""


def _set_eth_profile(mode: str, force: bool = False):
    """mode='dmx' -> IP statico da DMX_ETH_ADDRESS, never-default; 'normal'
    -> DHCP. Avvolta in try/except apposta: una rete Art-Net senza DHCP fa
    restare appeso `nmcli connection up` finche' non scade il suo stesso
    timeout -- la riconfigurazione di rete non deve mai poter bloccare
    l'azione sul servizio."""
    try:
        name = _eth_connection_name()
        if not name:
            return
        # DMX_ETH_RESERVED=1 (18/12/2026, Pi Ingresso): la porta e' solo per il DMX,
        # resta sull'IP Art-Net (never-default) anche a servizio spento -- tornando a
        # DHCP aveva preso il gateway dal DHCP della rete show e tolto la LAN al WiFi.
        # force=True solo per liberare una porta che smette di essere quella DMX.
        if mode != "dmx" and not force and _dmx_conf_value("DMX_ETH_RESERVED").lower() in ("1", "yes", "true"):
            mode = "dmx"
        if mode == "dmx":
            addr = _dmx_eth_address()
            if not addr:
                log("DMX_ETH_ADDRESS non impostato in /etc/gaia/dmx.conf, profilo eth invariato")
                return
            args = ["ipv4.method", "manual", "ipv4.addresses", addr,
                    "ipv4.gateway", "", "ipv4.never-default", "yes"]
        else:
            args = ["ipv4.method", "auto", "ipv4.addresses", "", "ipv4.never-default", "no"]
        subprocess.run(["nmcli", "connection", "modify", name] + args,
                        capture_output=True, timeout=10)
        subprocess.run(["nmcli", "-w", "5", "connection", "down", name],
                        capture_output=True, timeout=10)
        ok = subprocess.run(["nmcli", "-w", "5", "connection", "up", name],
                             capture_output=True, timeout=10).returncode == 0
        log(f"Profilo eth '{name}' → {mode} ({'OK' if ok else 'parziale (normale senza DHCP sulla rete DMX)'})")
    except Exception as e:
        log(f"_set_eth_profile({mode!r}): errore non bloccante ({e})")


def toggle_service(name: str, action: str) -> tuple[bool, str]:
    """systemctl start/stop + persistenza enabled in device.json."""
    if name not in _SVC_NAMES or action not in ("start", "stop"):
        return False, "servizio o azione non validi"
    cfg = _load_device_cfg()
    services = cfg.setdefault("services", {})
    if action == "start" and name in SVC_CONFLICTS:
        # systemd ferma l'altro da solo (Conflicts=): allinea solo il flag
        services.setdefault(SVC_CONFLICTS[name], {})["enabled"] = False
    if name == "dmx":
        _set_eth_profile("dmx" if action == "start" else "normal")
    r = _systemctl(action, f"gaia-{name}")
    if r.returncode != 0:
        return False, (r.stderr or r.stdout).strip()[:200]
    services.setdefault(name, {})["enabled"] = (action == "start")
    if action == "start" and name in CAMERA_CONSUMERS:
        _ensure_camera(cfg)
    _save_device_cfg(cfg)
    log(f"Servizio {name}: {action}")
    return True, ""


def _audio_user() -> pwd.struct_passwd:
    return pwd.getpwuid(os.stat(_GAIA_ROOT).st_uid)


def _wpctl(*args) -> subprocess.CompletedProcess:
    """wpctl nella sessione PipeWire dell'utente gaia (il portale è root)."""
    u = _audio_user()
    return subprocess.run(
        ["runuser", "-u", u.pw_name, "--", "env",
         f"XDG_RUNTIME_DIR=/run/user/{u.pw_uid}", "wpctl", *args],
        capture_output=True, text=True, timeout=10)


def get_volume() -> int | None:
    try:
        m = re.search(r"Volume:\s*([\d.]+)",
                      _wpctl("get-volume", "@DEFAULT_AUDIO_SINK@").stdout)
        return round(float(m.group(1)) * 100) if m else None
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


def set_volume(pct: int):
    _wpctl("set-volume", "@DEFAULT_AUDIO_SINK@", f"{max(0, min(100, int(pct)))}%")


def services_state() -> dict:
    cfg = _load_device_cfg()
    services = cfg.get("services", {})
    return {
        "services": [
            {"name": n, "icon": ic, "label": lb, "active": _svc_active(n),
             "enabled": services.get(n, {}).get("enabled", False)}
            for n, ic, lb in GAIA_SERVICES],
        "volume": get_volume(),
        "stanza": cfg.get("stanza"),
        "herb_preset": get_herb_preset(),
        "herb_drum_volume": get_drum_volume(),
        "livestream_source": get_livestream_source(),
        "stream_url": get_stream_url(),
        "dmx_eth": _dmx_eth_info(),
    }


# ── Captive portal ────────────────────────────────────────────────────
PORTAL_HTML = """<!DOCTYPE html>
<html lang="it"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Gaia — Configurazione WiFi</title>
<style>
 body{background:#0d1117;color:#e6edf3;font-family:system-ui;margin:0;
      display:flex;justify-content:center;min-height:100vh}
 .box{width:100%;max-width:420px;padding:24px}
 h1{color:#00ffcc;font-size:1.5rem;margin:16px 0 4px}
 p.sub{color:#8b949e;margin:0 0 20px;font-size:.9rem}
 label{display:block;color:#8b949e;font-size:.8rem;margin:14px 0 4px;text-transform:uppercase}
 select,input{width:100%;box-sizing:border-box;padding:14px;font-size:1.05rem;
      background:#161b22;color:#e6edf3;border:1px solid #30363d;border-radius:10px}
 button{width:100%;margin-top:22px;padding:16px;font-size:1.1rem;font-weight:600;
      background:#00ffcc;color:#0d1117;border:none;border-radius:10px;min-height:56px}
 button:disabled{opacity:.5}
 .err{background:#3d1d20;border:1px solid #f85149;color:#f85149;
      padding:10px 14px;border-radius:8px;margin-top:16px;font-size:.9rem}
 .ok{background:#12261e;border:1px solid #2ea043;color:#3fb950;
      padding:10px 14px;border-radius:8px;margin-top:16px;font-size:.95rem}
 .ring{width:64px;height:64px;border-radius:50%;border:3px solid #00ffcc;
      margin:8px auto 0;box-shadow:0 0 24px #00ffcc55}
 h2{font-size:.85rem;color:#8b949e;margin:26px 0 10px;text-transform:uppercase;letter-spacing:.06em}
 .svc{display:flex;align-items:center;gap:10px;padding:10px 12px;background:#161b22;
      border:1px solid #30363d;border-radius:10px;margin-bottom:8px}
 .svc .nm{flex:1;font-size:.95rem}
 .dot{width:10px;height:10px;border-radius:50%;background:#30363d;flex-shrink:0}
 .dot.on{background:#3fb950;box-shadow:0 0 8px #3fb95088}
 .svc button{width:auto;margin:0;padding:8px 14px;min-height:40px;font-size:.85rem;border-radius:8px}
 .svc button.stop{background:#21262d;color:#e6edf3;border:1px solid #30363d}
 .volrow{display:flex;align-items:center;gap:12px;padding:4px 2px;font-size:1.1rem}
 .volrow input{flex:1;accent-color:#00ffcc;padding:0}
 .volrow span.pct{width:48px;text-align:right;font-size:.9rem;color:#8b949e}
 details{margin-top:26px}
 summary{color:#8b949e;font-size:.85rem;text-transform:uppercase;letter-spacing:.06em;
      cursor:pointer;margin-bottom:4px}
 .ghost{background:none;border:1px solid #30363d;color:#8b949e;font-weight:400;
      min-height:44px;padding:10px;font-size:.9rem}
</style></head><body><div class="box">
<div class="ring"></div>
<h1>Ciao, sono Gaia</h1>
<p class="sub">%SUBTITLE%</p>
%ERROR%
<h2>Servizi</h2>
<div id="svcs" style="color:#8b949e;font-size:.9rem">carico…</div>
<div id="dmxnet" style="display:none;margin:-2px 0 8px;padding:10px 12px;background:#161b22;border:1px solid #30363d;border-radius:10px;font-size:.85rem">
  <div style="color:#8b949e;margin-bottom:6px">💡 Porta rete DMX</div>
  <select id="dmxiface" style="margin-bottom:6px"></select>
  <div id="dmxifaceinfo" style="color:#8b949e;font-size:.75rem;margin:-2px 0 8px"></div>
  <button style="width:auto;margin:0;padding:8px 14px;min-height:40px;font-size:.85rem;border-radius:8px"
    onclick="setDmxIface()">Applica</button>
</div>
<div class="volrow" style="margin-top:6px">🎼<select id="herbpreset" style="flex:1"></select>
  <button style="width:auto;margin:0;padding:8px 14px;min-height:40px;font-size:.85rem;border-radius:8px"
    onclick="setPreset(this)">Applica</button></div>
<div class="volrow">🥁<input type="range" id="herbdrumvol" min="0" max="100" value="100"
  oninput="document.getElementById('herbdrumvollab').textContent=this.value+'%'"
  onchange="setDrumVolume(this.value)"><span class="pct" id="herbdrumvollab">—</span></div>
<div class="volrow" style="margin-top:6px">📡<select id="livestreamsource" style="flex:1">
  <option value="mic">Microfono</option><option value="library">Libreria locale</option></select>
  <button style="width:auto;margin:0;padding:8px 14px;min-height:40px;font-size:.85rem;border-radius:8px"
    onclick="setLivestreamSource(this)">Applica</button></div>
<div id="streamlink" style="font-size:.8rem;color:#8b949e;margin:-2px 0 6px;word-break:break-all"></div>
<div class="volrow">🔊<input type="range" id="vol" min="0" max="100" value="60"
  oninput="document.getElementById('vollab').textContent=this.value+'%'"
  onchange="setVol(this.value)"><span class="pct" id="vollab">—</span></div>
<details %WIFI_OPEN%><summary>Rete WiFi</summary>
<form onsubmit="return send(this)">
  <label>Rete WiFi</label>
  <select name="ssid" id="ssid">%OPTIONS%</select>
  <label>Password WiFi</label>
  <input name="psk" type="password" autocomplete="off" placeholder="password della rete">
  <label>Stanza (opzionale)</label>
  <input name="stanza" placeholder="es. ingresso, salotto…" autocapitalize="none">
  <button id="btn" type="submit">Connetti Gaia →</button>
</form>
<div id="msg"></div>
</details>
<button class="ghost" style="width:100%;margin-top:26px"
  onclick="if(confirm('Riavviare Gaia?'))fetch('/reboot',{method:'POST'})">↻ Riavvia Gaia</button>
<button class="ghost" style="width:100%;margin-top:10px"
  onclick="if(confirm('Spegnere Gaia? Per riaccenderlo servirà staccare/riattaccare l\\'alimentazione.'))fetch('/shutdown',{method:'POST'})">⏻ Spegni Gaia</button>
<script>
function send(f){
  document.getElementById('btn').disabled = true;
  var ssid = f.ssid.value;
  fetch('/connect', {method:'POST', headers:{'Content-Type':'application/json'},
    body: JSON.stringify({ssid:ssid, psk:f.psk.value, stanza:f.stanza.value.trim().toLowerCase()})})
  .then(r=>r.json()).then(d=>{
    var msg = %IS_AP%
      ? ('Sto provando a connettermi a <b>'+ssid+'</b>…<br>' +
         'Se la rete <b>%SSID%</b> sparisce, ha funzionato: ricollega il telefono al WiFi di casa.<br>' +
         'Se riappare, la password era sbagliata: riprova.')
      : ('Sto provando a connettermi a <b>'+ssid+'</b>…<br>' +
         'Se questa pagina smette di rispondere dopo qualche secondo, il cambio è riuscito: il Pi ora '+
         'ha un nuovo indirizzo IP sulla rete <b>'+ssid+'</b>, raggiungilo da lì.<br>' +
         'Se questa pagina resta raggiungibile e ricarichi tra poco senza vedere errori qui sotto, '+
         'ha funzionato ma sei rimasto sulla stessa rete di prima.');
    document.getElementById('msg').innerHTML = '<div class="ok">'+msg+'</div>';
  }).catch(()=>{ document.getElementById('btn').disabled = false; });
  return false;
}
function svcRow(s){
  // Link al mini menu web locale del Pi (pi/dmx/main.py, porta 8099) --
  // solo per dmx, stesso host di questa pagina qualunque sia la rete da
  // cui la si apre (hotspot captive o LAN normale), vedi
  // pi/CLAUDE.md "webserver locale" per il perché esiste.
  var link = s.name==='dmx'
    ? ' <a href="http://'+location.hostname+':8099/dmx-touch.html" target="_blank" style="color:#00ffcc;font-size:.75rem">🔗 web locale</a>'
    : '';
  return '<div class="svc"><span class="dot '+(s.active?'on':'')+'"></span>'+
    '<span class="nm">'+s.icon+' '+s.label+link+'</span>'+
    '<button class="'+(s.active?'stop':'')+'" onclick="toggle(\\''+s.name+'\\','+s.active+',this)">'+
    (s.active?'Spegni':'Accendi')+'</button></div>';
}
var HERB_PRESETS = [["pentatonica_calma","Pentatonica calma"],["accordi_maggiori","Accordi maggiori"],
  ["drone_modale","Drone modale"],["arpeggio_arioso","Arpeggio arioso"],["blues_notturno","Blues notturno"],
  ["cromatico_libero","Cromatico libero"],["ambient_profondo","Ambient profondo"],
  ["ambient_cristallino","Ambient cristallino"],["ambient_notturno","Ambient notturno"],
  ["ambient_respiro","Ambient respiro"],["ambient_alba","Ambient alba"],
  ["melodico_cantabile","Melodico cantabile"],["drone_infinito","Drone infinito"],
  ["arabeggiante","Arabeggiante"]];
document.getElementById('herbpreset').innerHTML =
  HERB_PRESETS.map(function(p){return '<option value="'+p[0]+'">'+p[1]+'</option>';}).join('');
function render(d){
  document.getElementById('svcs').innerHTML = d.services.map(svcRow).join('');
  var v = document.getElementById('vol');
  if(d.volume!=null && document.activeElement!==v){
    v.value = d.volume;
    document.getElementById('vollab').textContent = d.volume+'%';
  }
  var p = document.getElementById('herbpreset');
  if(d.herb_preset && document.activeElement!==p) p.value = d.herb_preset;
  var dv = document.getElementById('herbdrumvol');
  if(d.herb_drum_volume!=null && document.activeElement!==dv){
    dv.value = d.herb_drum_volume;
    document.getElementById('herbdrumvollab').textContent = d.herb_drum_volume+'%';
  }
  var ls = document.getElementById('livestreamsource');
  if(d.livestream_source && document.activeElement!==ls) ls.value = d.livestream_source;
  if(d.stream_url) document.getElementById('streamlink').innerHTML =
    'Link stream: <a href="'+d.stream_url+'" style="color:#00ffcc" target="_blank">'+d.stream_url+'</a>';
  // Selettore porta DMX -- visibile SOLO se ci sono 2+ porte Ethernet
  // (un solo NIC non lascia nulla da scegliere). Vedi _dmx_eth_info()
  // in provision.py: "selected" è DMX_ETH_IFACE da dmx.conf, vuoto se
  // non impostato (comportamento storico "prima trovata").
  var box = document.getElementById('dmxnet');
  var devs = (d.dmx_eth && d.dmx_eth.devices) || [];
  if(devs.length > 1){
    box.style.display = '';
    var sel = document.getElementById('dmxiface');
    if(document.activeElement !== sel){
      sel.innerHTML = devs.map(function(e){
        return '<option value="'+e.device+'"'+(e.device===d.dmx_eth.selected?' selected':'')+'>'+
          e.device+(e.ip?' — '+e.ip:' — nessun IP')+'</option>';
      }).join('');
    }
    document.getElementById('dmxifaceinfo').textContent = d.dmx_eth.selected
      ? 'In uso ora: ' + d.dmx_eth.selected
      : 'Nessuna scelta esplicita — userò la prima Ethernet trovata (rischioso con più porte)';
  } else {
    box.style.display = 'none';
  }
}
function setDmxIface(){
  var sel = document.getElementById('dmxiface');
  if(!sel.value) return;
  fetch('/dmx/eth',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({iface: sel.value})})
  .then(r=>r.json()).then(d=>{ render(d); if(d.error) alert(d.error); })
  .catch(()=>loadSvcs());
}
function loadSvcs(){ fetch('/services').then(r=>r.json()).then(render).catch(()=>{}); }
function setPreset(btn){
  var sel = document.getElementById('herbpreset');
  btn.disabled = true; btn.textContent = '…';
  fetch('/herbarium/preset',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({preset: sel.value})})
  .then(r=>r.json()).then(d=>{ btn.disabled=false; btn.textContent='Applica'; if(d.error) alert(d.error); })
  .catch(()=>{ btn.disabled=false; btn.textContent='Applica'; });
}
function setDrumVolume(v){
  fetch('/herbarium/drum_volume',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({value:+v})});
}
function setLivestreamSource(btn){
  var sel = document.getElementById('livestreamsource');
  btn.disabled = true; btn.textContent = '…';
  fetch('/livestream/source',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({source: sel.value})})
  .then(r=>r.json()).then(d=>{ btn.disabled=false; btn.textContent='Applica'; if(d.error) alert(d.error); })
  .catch(()=>{ btn.disabled=false; btn.textContent='Applica'; });
}
function toggle(name,active,btn){
  btn.disabled = true; btn.textContent = '…';
  fetch('/service',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({service:name, action:active?'stop':'start'})})
  .then(r=>r.json()).then(d=>{ render(d); if(d.error) alert(d.error); })
  .catch(()=>loadSvcs());
}
function setVol(v){
  fetch('/volume',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({value:+v})});
}
loadSvcs(); setInterval(loadSvcs, 10000);
</script>
</div></body></html>"""

# Endpoint di rilevamento captive dei vari OS: qualsiasi GET fuori da "/"
# riceve un redirect → il telefono apre il popup del portale.
CAPTIVE_PROBES = ("/generate_204", "/gen_204", "/hotspot-detect.html",
                  "/connecttest.txt", "/ncsi.txt", "/success.txt",
                  "/canonical.html", "/redirect")


class PortalHandler(BaseHTTPRequestHandler):

    timeout = 30  # difesa aggiuntiva: una read() ferma (es. POST con
    # Content-Length dichiarato ma corpo mai arrivato tutto) chiude il
    # thread invece di tenerlo bloccato per sempre -- vedi nota in
    # start_portal().

    def end_headers(self):
        # Senza questo, un browser (kiosk Chromium o web da un altro
        # device) puo' servire una pagina vecchia dalla cache -- stesso
        # problema gia' trovato su pi/dmx/main.py (webserver locale del
        # menu touch), stesso fix qui: il portale e' dinamico (stato
        # servizi, scan WiFi), non va mai cachato.
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def _send_json(self, obj, code=200):
        body = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", len(body))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = urlparse(self.path).path
        if path == "/status":
            with _state_lock:
                self._send_json({k: _state[k] for k in ("mode", "last_error")})
            return
        if path == "/services":
            self._send_json(services_state())
            return
        with _state_lock:
            cur_mode = _state["mode"]
        if path != "/":
            if cur_mode == "ap":
                # probe captive → redirect al portale (solo in hotspot)
                self.send_response(302)
                self.send_header("Location", "http://10.42.0.1/")
                self.end_headers()
            else:
                self.send_response(404)
                self.end_headers()
            return
        if cur_mode != "ap":
            # Online (gestione rete da LAN): scan fresco a ogni apertura —
            # in AP mode invece lo scan è fatto prima di accendere l'hotspot
            # perché l'AP occupa la radio.
            fresh = scan_wifi()
            with _state_lock:
                if fresh:
                    _state["ssids"] = fresh
        with _state_lock:
            ssids = list(_state["ssids"])
            err   = _state["last_error"]
        opts = "".join(
            f'<option value="{s["ssid"]}">{s["ssid"]}  ({s["signal"]}%)</option>'
            for s in ssids) or '<option value="">nessuna rete trovata</option>'
        subtitle = ("Accendi i servizi che vuoi qui sotto — funziono anche da sola. "
                    "Oppure collegami alla rete WiFi di casa."
                    if cur_mode == "ap" else
                    "Sono online. Da qui gestisci i miei servizi e la rete WiFi — se qualcosa "
                    "va storto, dopo 3 minuti accendo l'hotspot di soccorso Gaia-Setup.")
        html = (PORTAL_HTML
                .replace("%OPTIONS%", opts)
                .replace("%SUBTITLE%", subtitle)
                .replace("%SSID%", AP_SSID)
                .replace("%IS_AP%", "true" if cur_mode == "ap" else "false")
                .replace("%WIFI_OPEN%", "open" if cur_mode == "ap" else "")
                .replace("%ERROR%", f'<div class="err">Ultimo tentativo fallito: {err}</div>' if err else ""))
        body = html.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", len(body))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        path = urlparse(self.path).path
        length = int(self.headers.get("Content-Length", 0))
        try:
            body = json.loads(self.rfile.read(length)) if length else {}
        except ValueError:
            self.send_response(400); self.end_headers(); return

        if path == "/connect":
            ssid = (body.get("ssid") or "").strip()
            with _state_lock:
                _state["submitted"] = {
                    "ssid": ssid,
                    "psk": body.get("psk") or "",
                    "stanza": (body.get("stanza") or "").strip(),
                }
            log(f"Portale: credenziali ricevute per '{ssid}'")
            self._send_json({"ok": True})
            return

        if path == "/service":
            ok, err = toggle_service((body.get("service") or "").strip(),
                                     (body.get("action") or "").strip())
            state = services_state()
            state["ok"] = ok
            if err:
                state["error"] = err
            self._send_json(state)
            return

        if path == "/volume":
            try:
                set_volume(int(body.get("value")))
            except (TypeError, ValueError):
                self._send_json({"ok": False}, 400)
                return
            self._send_json({"ok": True, "volume": get_volume()})
            return

        if path == "/herbarium/preset":
            ok, err = set_herb_preset((body.get("preset") or "").strip())
            resp = {"ok": ok, "herb_preset": get_herb_preset()}
            if err:
                resp["error"] = err
            self._send_json(resp)
            return

        if path == "/herbarium/drum_volume":
            try:
                ok, err = set_drum_volume(int(body.get("value")))
            except (TypeError, ValueError):
                self._send_json({"ok": False, "error": "valore non valido"}, 400)
                return
            resp = {"ok": ok, "herb_drum_volume": get_drum_volume()}
            if err:
                resp["error"] = err
            self._send_json(resp)
            return

        if path == "/livestream/source":
            ok, err = set_livestream_source((body.get("source") or "").strip())
            resp = {"ok": ok, "livestream_source": get_livestream_source()}
            if err:
                resp["error"] = err
            self._send_json(resp)
            return

        if path == "/dmx/eth":
            new_iface = (body.get("iface") or "").strip()
            if not new_iface:
                self._send_json({"ok": False, "error": "iface mancante"}, 400)
                return
            old_iface = _dmx_conf_value("DMX_ETH_IFACE")
            if old_iface and old_iface != new_iface:
                # Libera la vecchia porta (torna a DHCP) PRIMA di scrivere
                # il nuovo valore -- _set_eth_profile legge DMX_ETH_IFACE
                # da dmx.conf ad ogni chiamata, deve ancora leggere quello
                # vecchio qui.
                _set_eth_profile("normal", force=True)
            _set_dmx_conf_value("DMX_ETH_IFACE", new_iface)
            if _svc_active("dmx"):
                _set_eth_profile("dmx")  # ora risolve sulla nuova porta
            state = services_state()
            state["ok"] = True
            self._send_json(state)
            return

        if path == "/reboot":
            log("Riavvio richiesto dal portale")
            self._send_json({"ok": True})
            threading.Timer(2, lambda: subprocess.run(["systemctl", "reboot"])).start()
            return

        if path == "/shutdown":
            log("Spegnimento richiesto dal portale")
            self._send_json({"ok": True})
            threading.Timer(2, lambda: subprocess.run(["systemctl", "poweroff"])).start()
            return

        self.send_response(404); self.end_headers()

    def log_message(self, *_):
        pass


def start_portal() -> ThreadingHTTPServer:
    # ThreadingHTTPServer (non HTTPServer): con un server a thread singolo,
    # un client rimasto appeso a meta' richiesta (es. rfile.read() di una
    # POST con Content-Length dichiarato ma corpo mai arrivato tutto --
    # niente timeout sul socket) blocca l'intero accept loop e nessuno
    # risponde piu', nemmeno da localhost (trovato dal vivo 2026-10-15 su
    # Pi Ingresso: coda di accept piena, 0% CPU, nessun processo figlio --
    # il thread del server era bloccato in una read, non in una nmcli).
    srv = ThreadingHTTPServer(("0.0.0.0", PORTAL_PORT), PortalHandler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    log(f"Portale HTTP attivo su :{PORTAL_PORT}")
    return srv


# ── Main loop ─────────────────────────────────────────────────────────
def main():
    log(f"Avvio — AP SSID: {AP_SSID}, iface: {AP_IFACE}, force_ap: {FORCE_AP}")
    ap_down()   # pulizia: nessun hotspot orfano da run precedenti

    # Portale SEMPRE attivo (2026-07-10): anche online serve la pagina di
    # gestione rete su http://<ip-lan>/ — cambio rete senza aspettare il
    # soccorso hotspot. La rete di sicurezza resta: se il cambio va male e
    # il Pi finisce offline, dopo OFFLINE_GRACE_S nasce comunque l'AP.
    portal = start_portal()
    offline_since = None
    ap_started_at = None

    while True:
        online = is_online() and not FORCE_AP

        with _state_lock:
            mode = _state["mode"]

        if online:
            if mode == "ap":
                log("Rete tornata: chiudo AP (il portale resta per la gestione da LAN)")
                ap_down()
            offline_since = None
            with _state_lock:
                _state["mode"] = "idle"
                _state["last_error"] = None
                sub = _state["submitted"]
                _state["submitted"] = None
            if sub:
                # Cambio rete richiesto DA ONLINE: tenta il join; se fallisce,
                # NetworkManager riaggancia il profilo precedente (autoconnect)
                # e in ultima istanza scatta il soccorso hotspot.
                log(f"Cambio rete da online → '{sub['ssid']}'")
                save_stanza(sub["stanza"])
                time.sleep(2)          # lascia arrivare la risposta HTTP al client
                ok, err = try_connect(sub["ssid"], sub["psk"])
                with _state_lock:
                    _state["last_error"] = None if ok else (err or "connessione fallita")
                log(f"Cambio rete: {'OK' if ok else 'FALLITO — ' + str(err)}")
            time.sleep(CHECK_S)
            continue

        # ── offline ──
        if offline_since is None:
            offline_since = time.time()
            log("Offline: aspetto autoconnect NetworkManager "
                f"({0 if FORCE_AP else OFFLINE_GRACE_S}s di grazia)")

        if not FORCE_AP and time.time() - offline_since < OFFLINE_GRACE_S:
            time.sleep(5)
            continue

        if mode != "ap":
            # Scan PRIMA di accendere l'AP
            with _state_lock:
                _state["ssids"] = scan_wifi()
                log(f"Scan: {len(_state['ssids'])} reti")
            if not ap_up():
                time.sleep(30)
                continue
            if portal is None:
                portal = start_portal()
            ap_started_at = time.time()
            with _state_lock:
                _state["mode"] = "ap"
            log(f"AP attivo: SSID={AP_SSID} pass={AP_PASSWORD} portale=http://10.42.0.1/")

        # ── in AP mode: attendi credenziali dal portale ──
        with _state_lock:
            sub = _state["submitted"]
            _state["submitted"] = None

        if sub:
            with _state_lock:
                _state["mode"] = "connecting"
            save_stanza(sub["stanza"])
            time.sleep(2)          # lascia arrivare la risposta HTTP al client
            ap_down()
            ok, err = try_connect(sub["ssid"], sub["psk"])
            if ok:
                with _state_lock:
                    _state["mode"] = "idle"
                    _state["last_error"] = None
                offline_since = None
                continue
            with _state_lock:
                _state["mode"] = "starting"   # ricrea AP al giro dopo
                _state["last_error"] = err or "connessione fallita"
            continue

        # Ritenta le reti note ogni AP_RETRY_S (router tornato acceso?)
        if not FORCE_AP and ap_started_at and time.time() - ap_started_at > AP_RETRY_S:
            log(f"Nessuna configurazione da {AP_RETRY_S}s: provo autoconnect per {RETRY_WINDOW_S}s")
            ap_down()
            with _state_lock:
                _state["mode"] = "starting"
            deadline = time.time() + RETRY_WINDOW_S
            while time.time() < deadline:
                if is_online():
                    break
                time.sleep(5)
            continue

        time.sleep(3)


if __name__ == "__main__":
    main()
