#!/usr/bin/env python3
"""
GAIA OPS Agent — implementazione di riferimento del CONTRATTO agent
Windows (docs/agent-windows-contract.md): STESSO agent.py su ogni macchina
Windows del progetto (oggi: ops-silvermini2, le installazioni touring in
minipc/installation/) — vedi quel documento prima di modificare questo
file, e propagare ogni modifica strutturale anche alla copia gemella (il
repo duplica il file invece di importarlo cross-directory, stesso
principio gia' documentato per net_resolve.py: ogni cartella deploy e'
autosufficiente).

Comportamento differenziato SOLO da services.json (non da branch nel
codice): "watchdog" (riavvio automatico dei servizi caduti), "conflicts"
per servizio, "camera_consumers" — assenti/false nel manifest, la relativa
funzione e' semplicemente un no-op innocuo.

Gestisce processi locali (subprocess) invece di systemctl (che non esiste su
Windows). Stessa interfaccia MQTT di pi/agent/agent.py:
  - pubblica: gaia/device/{id}/status  (heartbeat ogni 30s, retain=True)
  - ascolta:  gaia/device/{id}/command
  - ascolta:  gaia/device/all/command

Le definizioni dei servizi vengono da services.json (manifest locale, non
hardcoded come in local_agent.py) — vedi quel file per cmd/cwd/env_extra.
"""
import json
import msvcrt
import os
import re
import signal
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import hashlib
import base64
from datetime import datetime, timezone

import paho.mqtt.client as mqtt
import psutil
import net_resolve
import discovery
import control_page

# ── Singleton lock (msvcrt invece di fcntl — non esiste su Windows) ──────────
_DIR = os.path.dirname(os.path.abspath(__file__))
_LOCK_FILE = os.path.join(_DIR, "agent.lock")
_lock_fh = None


class _RotatingConsole:
    """Sostituisce sys.stdout/stderr: pythonw.exe non ha una console reale,
    quindi senza un redirect esplicito i print() andrebbero persi (o in
    crash se sys.stdout e' None) -- e senza QUESTA classe la codepage
    locale (es. cp1252) mandava in crash print() con UnicodeEncodeError sui
    log dei sottoprocessi (accenti, frecce): sostituisce anche il vecchio
    `sys.stdout.reconfigure(encoding="utf-8", ...)`, ora ridondante dato che
    apriamo il file noi stessi in utf-8.

    Scrive su agent.log con rotazione a dimensione massima -- fatto qui
    invece che con un redirect `>>` di cmd.exe (run_agent.bat, prima)
    perche' un handle ereditato dalla shell resta aperto sul file per tutta
    la vita del processo e blocca il rename in rotazione (PermissionError
    su Windows). Trovato dal vivo 2026-09-29: agent.log su OPS arrivato a
    483MB, mai ruotato da quando esiste. run_agent.bat non redirige piu' su
    questo file (solo su NUL, rete di sicurezza se questa classe fallisse
    ad avviarsi)."""

    def __init__(self, path, max_bytes=20 * 1024 * 1024, backups=5):
        self._path = path
        self._max_bytes = max_bytes
        self._backups = backups
        self._lock = threading.Lock()
        self._fh = open(path, "a", encoding="utf-8", errors="replace")

    def write(self, s):
        with self._lock:
            try:
                self._fh.write(s)
                self._fh.flush()
                if self._fh.tell() >= self._max_bytes:
                    self._rotate()
            except Exception:
                pass
        return len(s)

    def flush(self):
        with self._lock:
            try:
                self._fh.flush()
            except Exception:
                pass

    def isatty(self):
        return False

    def _rotate(self):
        try:
            self._fh.close()
            for i in range(self._backups - 1, 0, -1):
                src, dst = f"{self._path}.{i}", f"{self._path}.{i + 1}"
                if os.path.exists(src):
                    if os.path.exists(dst):
                        os.remove(dst)
                    os.rename(src, dst)
            if os.path.exists(self._path):
                dst1 = f"{self._path}.1"
                if os.path.exists(dst1):
                    os.remove(dst1)
                os.rename(self._path, dst1)
        finally:
            self._fh = open(self._path, "a", encoding="utf-8", errors="replace")


try:
    sys.stdout = sys.stderr = _RotatingConsole(os.path.join(_DIR, "agent.log"))
except Exception:
    pass


def _acquire_lock():
    global _lock_fh
    _lock_fh = open(_LOCK_FILE, "w+")
    try:
        msvcrt.locking(_lock_fh.fileno(), msvcrt.LK_NBLCK, 1)
        _lock_fh.write(str(os.getpid()))
        _lock_fh.flush()
    except OSError:
        print("[Agent] Un'altra istanza è già in esecuzione. Uscita.")
        sys.exit(1)


# ── Manifest servizi ──────────────────────────────────────────────────────
MANIFEST_FILE = os.path.join(_DIR, "services.json")
with open(MANIFEST_FILE, encoding="utf-8") as f:
    _manifest = json.load(f)

# services.local.json (facoltativo, fuori da git, 2026-10-30): differenze di
# QUESTA macchina rispetto al manifest versionato -- percorsi utente diversi
# (touring: C:\Users\nicol invece di vsvis), .toe in altre cartelle, servizi
# in piu'. Stesso formato di services.json: chiavi in cima sostituite, ogni
# servizio fuso campo per campo ("cmd" si riscrive intero), null rimuove il
# servizio. Senza il file non cambia nulla.
MANIFEST_LOCAL_FILE = os.path.join(_DIR, "services.local.json")
if os.path.exists(MANIFEST_LOCAL_FILE):
    with open(MANIFEST_LOCAL_FILE, encoding="utf-8") as f:
        _local = json.load(f)
    for _k, _v in _local.items():
        if _k != "services":
            _manifest[_k] = _v
    for _svc, _patch in _local.get("services", {}).items():
        if _patch is None:
            _manifest["services"].pop(_svc, None)
        else:
            _manifest["services"].setdefault(_svc, {}).update(_patch)

MACHINE_ROLE     = _manifest.get("machine_role", "ops")
_SERVICE_DEFS    = _manifest["services"]
CAMERA_CONSUMERS = tuple(_manifest.get("camera_consumers", []))
# Contratto agent Windows (docs/agent-windows-contract.md): stesso agent.py
# su ogni macchina Windows, comportamento differenziato da services.json E
# da _cfg["watchdog"] (quest'ultimo LIVE, non serve un redeploy per
# cambiarlo -- vedi set_config). "watchdog":true = riavvia da solo un
# servizio "enabled" che risulta caduto (macchina non presidiata, es.
# installazione touring). false = mai (macchina presidiata come OPS: un
# utente puo' chiudere TD a mano dal suo stesso tasto X per alleggerire la
# macchina senza che l'agent glielo rilanci sotto -- vedi incidente reale
# 2026-09-02 in project-architettura-core-ops). WATCHDOG_DEFAULT e' solo il
# valore iniziale/di fabbrica (services.json, immutabile senza redeploy) --
# per una macchina che puo' essere ora presidiata ora no (es. un portatile
# di test, richiesto esplicitamente 2026-09-29) usa quello per il primo
# avvio, poi cambialo dal vivo con {"action":"set_config","watchdog":bool}.
WATCHDOG_DEFAULT = bool(_manifest.get("watchdog", False))

# Modalita' LiveShow (8/12/2026): durante uno show la macchina tiene accesi solo i servizi che
# servono. "liveshow" nel manifest (services.json, o services.local.json per macchina):
#   {"stop": [servizi dell'agent da spegnere], "docker": [container da fermare]}
# Accesa: spegne quelli accesi (come "disable": il watchdog non li rilancia) e ferma i container.
# Spenta: riaccende solo quelli che aveva spento lei. Stato in agent_config.json ("liveshow"),
# quindi resta dopo un riavvio. Comando MQTT {"action":"liveshow","value":true|false} (anche su
# gaia/device/all/command: tutte le macchine insieme) o il pulsante della pagina 8796.
_LIVESHOW = _manifest.get("liveshow") or {}
LIVESHOW_STOP = [k for k in _LIVESHOW.get("stop", []) if k in _SERVICE_DEFS and k != "camera"]
LIVESHOW_DOCKER = [c for c in _LIVESHOW.get("docker", []) if isinstance(c, str) and re.fullmatch(r"[\w.-]+", c)]

CONFIG_FILE = os.path.join(_DIR, "agent_config.json")

# File di override opzionale per il broker (2026-10-13, pilot "Gaia
# Portable"): un MQTT_HOST/MQTT_PORT passato come env var al processo non
# arriva sempre al processo che fa davvero il lavoro -- su OPS un
# meccanismo esterno (lo stesso duplicato mai risolto, vedi
# project-architettura-core-ops) rilancia questo stesso agent.py come
# figlio via un altro interprete Python senza ereditare l'environment del
# genitore, quindi l'env var si perde. Il file invece viene letto da QUALUNQUE
# processo che esegue questo script da questa stessa cartella, a prescindere
# da come e' stato lanciato -- niente redeploy per cambiarlo, basta scrivere
# mqtt_override.json accanto ad agent.py. L'env var resta comunque la
# priorita' piu' alta dove arriva per davvero (es. pi/agent.py su Linux).
MQTT_OVERRIDE_FILE = os.path.join(_DIR, "mqtt_override.json")


def _load_mqtt_override() -> dict:
    try:
        with open(MQTT_OVERRIDE_FILE, encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {}


_mqtt_override = _load_mqtt_override()
MQTT_HOST = os.getenv("MQTT_HOST", _mqtt_override.get("mqtt_host", "192.168.1.142"))
MQTT_PORT = int(os.getenv("MQTT_PORT", _mqtt_override.get("mqtt_port", 1883)))
_mqtt = None

# Ri-scoperta automatica dopo disconnessione prolungata (2026-09-19, bug
# reale trovato due volte dal vivo -- Corridoio su pi/agent.py e la macchina
# installazione di Palazzo Ducale dopo un riavvio reale: discovery.discover()
# gira UNA SOLA VOLTA all'avvio del processo; se la prima scelta si rivela
# irraggiungibile solo al connect vero, paho continua a ritentare lo STESSO
# host morto in eterno col solo backoff di reconnect_delay_set, mai una nuova
# discovery -- unico modo per uscirne era riavviare l'agent a mano. Portato
# su OPS 2026-09-29 dopo l'incidente della LAN demo (IP di OPS cambiato piu'
# volte in un mattino, vedi project-evento-25-settembre): utile ovunque, non
# solo per le macchine fuori LAN.
_mqtt_connected = False
_last_disconnect_ts = time.time()
_next_rediscovery_ts = 0
RECOVERY_THRESHOLD = 90
HEARTBEAT_INTERVAL = 30

# Watchdog (solo se _cfg["watchdog"] e' vero al momento, vedi sopra) —
# riavvia da solo un
# servizio "enabled" caduto, ritenta a oltranza, notifica Telegram dopo N
# fallimenti consecutivi (MAI un reboot automatico dell'intera macchina).
WATCHDOG_INTERVAL    = 30
# Watchdog veloce (2026-12-01): i servizi con "watchdog_fast": true nel manifest (oggi il motore
# video della touring, che deve tornare in onda entro pochi secondi) si controllano ogni secondo
# invece che ogni 30; il giro lento li salta. Vale solo con il watchdog acceso.
WATCHDOG_FAST_INTERVAL = 1.0
WATCHDOG_ALERT_AFTER = 5

# Mocap OSC diretto a TD (canale 7, pi/mediapipe/README.md) — stesso
# campo/contratto di pi/agent.py e minipc/local_agent.py (2026-09-29),
# portato qui il 2026-09-30 dopo un bug reale trovato dal vivo: OPS ha
# SEMPRE mandato mocap (OSC_LANDMARKS=1 statico nell'env_extra di
# services.json), ma non pubblicava mai il campo osc_landmarks nel
# proprio status -- un client TD che filtra gaia/device/+/status per
# osc_landmarks==true non vedeva MAI OPS, pur essendo un sender reale e
# attivo. Seed dal valore statico gia' in services.json cosi' il campo
# e' corretto fin dal primo avvio senza bisogno di un set_config.
OSC_LANDMARKS_DEFAULT = (
    _SERVICE_DEFS.get("mediapipe", {}).get("env_extra", {}).get("OSC_LANDMARKS") == "1"
)

_DEFAULT_CFG = {
    "device_id": _manifest.get("device_id", f"ops-{socket.gethostname()}"),
    "stanza":    _manifest.get("stanza", "unknown"),
    "name":      _manifest.get("stanza", "unknown"),
    "services":  {k: {"enabled": False} for k in _SERVICE_DEFS if k != "camera"},
    # Spegnimento programmato ("HH:MM" o None) — stessa semantica di
    # minipc/installation/agent.py e pi/agent/agent.py, ora sul contratto
    # comune: controllabile da Admin/Telegram senza SSH su QUALSIASI Windows.
    "shutdown_at": None,
    # Live, vedi commento su WATCHDOG_DEFAULT sopra.
    "watchdog": WATCHDOG_DEFAULT,
    # Live, vedi commento su OSC_LANDMARKS_DEFAULT sopra.
    "osc_landmarks": OSC_LANDMARKS_DEFAULT,
}

# Guardia anti-doppio-trigger per lo shutdown programmato: l'orario viene
# controllato ogni WATCHDOG_INTERVAL/HEARTBEAT (30s), quindi un solo minuto
# HH:MM combacia per ~2 giri -- senza questa data scatterebbe due volte.
_last_scheduled_shutdown_date = None

# ── Stato globale ─────────────────────────────────────────────────────
_running    = True
_cfg        = {}
# RLock, non Lock: _sync_camera (che chiama _start_service -> _build_env,
# che rilegge _cfg) viene invocato da dentro un "with _cfg_lock" gia' preso
# in enable/disable/set_config — con un Lock semplice e' un deadlock certo
# (thread che aspetta un lock che tiene gia' lui stesso).
_cfg_lock   = threading.RLock()
_procs: dict = {}
_procs_lock = threading.Lock()
# Lock PER-CHIAVE (non uno globale) attorno a "controlla se gira -> ferma i
# conflitti -> avvia" di _start_service, cosi' due comandi 'enable' concorrenti
# per la STESSA chiave (es. TD Gaia che manda 'enable' piu' volte ravvicinate)
# non passano ENTRAMBI il controllo _is_running(key) prima che il primo abbia
# fatto in tempo a registrare il proprio Popen -- bug reale trovato dal vivo
# 2026-09-19 (evento 25/9): istanze duplicate di Herbarium/Yolo TD.
#
# Un lock GLOBALE unico (primo tentativo, poi trovato reale il problema
# descritto sotto) serializzava anche chiavi DIVERSE senza motivo (avviare
# touchdesigner_yolo bloccava touchdesigner_herbarium finche' non finiva, con
# _stop_conflicts che aspetta fino a 5s per processo fermato +
# CAMERA_RELEASE_DELAY) e soprattutto ha prodotto un DEADLOCK REALE dal vivo
# con un burst di comandi concorrenti (disable camera/yolo/mediapipe + enable
# di entrambi i progetti TD quasi simultanei) -- l'agent si e' bloccato per
# oltre 25 minuti, nessun heartbeat, causa esatta non isolata con certezza.
# Per-chiave riduce la contesa (chiavi diverse non si bloccano a vicenda) e
# l'acquire ha comunque un timeout (vedi sotto) come rete di sicurezza finale:
# l'agent non deve MAI piu' restare bloccato per sempre, qualunque sia la
# causa esatta di un blocco imprevisto.
_start_service_locks: dict = {}
_start_service_locks_guard = threading.Lock()
_START_LOCK_TIMEOUT = 15.0


def _get_start_lock(key: str) -> threading.RLock:
    with _start_service_locks_guard:
        lock = _start_service_locks.get(key)
        if lock is None:
            lock = threading.RLock()
            _start_service_locks[key] = lock
        return lock
# Processi orfani (istanze reali OS, non lanciate dal Popen di QUESTA
# istanza dell'agent) rilevati e adottati -- vedi _find_os_pid/_is_running.
_adopted_pids: dict = {}
_orphan_check_cache: dict = {}   # key -> (bool_alive, scaduto_a)
# Deve stare SOPRA HEARTBEAT_INTERVAL (30s) o il commento sopra ("non
# spammare PowerShell ad ogni heartbeat") e' falso -- bug reale trovato dal
# vivo 2026-09-29: con 20s < 30s la cache scadeva sempre PRIMA del prossimo
# heartbeat, quindi ogni servizio spento (nessun PID da adottare, il
# fast-path psutil in _is_running non si applica) riapriva comunque una
# PowerShell/conhost.exe visibile ad ogni ciclo. Il fast-path psutil copre
# gia' gli orfani TROVATI; questo TTL copre il caso "cercato e non
# trovato" (voice/kiosk quando spenti).
_ORPHAN_CHECK_TTL = 45.0
_start_ts   = time.monotonic()

# Watchdog: fallimenti consecutivi per servizio + se e' gia' stato mandato
# un alert per questa "striscia" di fallimenti (evita spam ad ogni giro dopo
# il primo alert, un solo avviso finche' non recupera). No-op se
# _cfg["watchdog"] e' falso al momento (vedi sopra).
_watchdog_fail_counts: dict = {}
_watchdog_alerted: set = set()


# ── Config persistence ────────────────────────────────────────────────
def load_config() -> dict:
    base = {k: v for k, v in _DEFAULT_CFG.items()}
    if os.path.exists(CONFIG_FILE):
        with open(CONFIG_FILE, encoding="utf-8") as f:
            saved = json.load(f)
        base.update({k: saved[k] for k in ("device_id", "stanza", "name", "updated", "shutdown_at", "watchdog", "osc_landmarks", "liveshow") if k in saved})
        for svc in _SERVICE_DEFS:
            if svc == "camera":
                continue
            if svc in saved.get("services", {}):
                base["services"][svc] = saved["services"][svc]
    else:
        save_config(base.copy())
    return base


def save_config(cfg: dict):
    cfg["updated"] = datetime.now(timezone.utc).isoformat()
    with open(CONFIG_FILE, "w", encoding="utf-8") as f:
        json.dump(cfg, f, indent=2)




def _service_endpoints(key: str, stanza: str, ip: str) -> dict:
    """Dove consumare ogni servizio — la parte 'semantica' del profilo
    (docs/gaia-semantico.md, contratto 1). Chi legge il profilo scopre gli
    endpoint senza hardcodare IP o topic."""
    if key == "camera":
        return {"mjpeg": f"http://{ip}:8766/video"}
    if key == "voice":
        return {"tts": f"gaia/voice/tts/{stanza}",
                "command": f"gaia/voice/command/{stanza}",
                "stats": f"gaia/voice/stats/{stanza}"}
    if key == "mediapipe":
        return {"pose": "gaia/mediapipe/pose"}
    if key == "yolo":
        return {"frame": f"gaia/{stanza}/frame",
                "snapshot": f"gaia/{stanza}/snapshot"}
    return {}


def detect_capabilities() -> dict:
    """Capability della macchina (F4 gaia-semantico). Su Windows i probe
    affidabili sono costosi: camera/mic via OpenCV/sounddevice al primo giro,
    poi cache; audio_out/display assunti presenti su questa workstation."""
    global _caps_cache
    if _caps_cache is not None:
        return _caps_cache
    caps = {"camera": False, "mic": False, "audio_out": True,
            "display": True, "midi": [], "i2c": False}
    try:
        import sounddevice as sd
        devs = sd.query_devices()
        caps["mic"] = any(d.get("max_input_channels", 0) > 0 for d in devs)
        caps["audio_out"] = any(d.get("max_output_channels", 0) > 0 for d in devs)
    except Exception:
        pass
    # MAI probare la webcam con VideoCapture qui: su Windows è esclusiva e
    # il probe la strapperebbe al camera_server. Se il servizio camera gira,
    # la capability è vera per definizione; altrimenti resta il default.
    try:
        caps["camera"] = _svc_status("camera") == "active" or "camera" in _SERVICE_DEFS
    except Exception:
        pass
    _caps_cache = caps
    return caps


_caps_cache = None


# ── Process management ────────────────────────────────────────────────
def _build_env(extra: dict) -> dict:
    env = os.environ.copy()
    with _cfg_lock:
        stanza    = _cfg.get("stanza", "unknown")
        device_id = _cfg.get("device_id", "unknown")
    env["CAMERA_NAME"] = stanza
    env["NODE_ID"]     = stanza
    env["DEVICE_ID"]   = device_id
    env["MQTT_HOST"]   = MQTT_HOST
    env["MQTT_PORT"]   = str(MQTT_PORT)
    env.update(extra)
    return env


def _http_check(url: str, timeout: float = 3.0) -> bool:
    try:
        with urllib.request.urlopen(url, timeout=timeout) as r:
            return 200 <= r.status < 300
    except Exception:
        return False


def _service_signature(key: str) -> str | None:
    """Stringa univoca usata per riconoscere il processo OS di 'key' --
    stesso path assoluto gia' verificato in _start_service (check_script),
    o l'ultimo argomento per i servizi con check_script=False (es. kiosk:
    --user-data-dir=... e' gia' univoco di suo, a differenza di "main.py"
    che da solo comparirebbe identico per yolo/mediapipe/voice/mediaplayer).
    Usata sia da _find_os_pid (scansione PowerShell) sia dal fast-path a
    PID noto in _is_running (verifica psutil, vedi li')."""
    defn = _SERVICE_DEFS.get(key)
    if not defn or defn.get("type") in ("docker", "http_check"):
        return None
    cmd = defn["cmd"]
    cwd = defn.get("cwd")
    if defn.get("signature"):
        # Esplicita nel manifest quando cmd[-1] da solo non e' univoco (es.
        # ollama: "serve" combacerebbe anche con camera_server.py)
        signature = defn["signature"]
    elif defn.get("check_script", True):
        signature = os.path.join(cwd, cmd[-1]) if cwd else cmd[-1]
    else:
        signature = cmd[-1]
    with _cfg_lock:
        signature = signature.replace("{STANZA}", _cfg.get("stanza", ""))
    return signature


def _find_os_pid(key: str) -> int | None:
    """Scansiona i processi OS reali per un'istanza di 'key' non tracciata
    da _procs -- serve quando l'AGENT STESSO e' stato riavviato (crash,
    aggiornamento Windows, un deploy) lasciando il vecchio sottoprocesso
    vivo come orfano: senza questo, _is_running si fida solo della memoria
    dell'istanza agent CORRENTE e non vede quello vecchio ancora attivo.
    Bug reale trovato dal vivo 2026-08-21 (kiosk: "stop"/"enable" da Admin
    rispondevano OK senza toccare il processo reale -- Edge con lo stesso
    --user-data-dir assorbe silenziosamente un secondo lancio invece di
    aprirne uno nuovo, nessun errore visibile).

    Usa psutil.process_iter() (chiamata nativa in-process, libreria gia'
    nel venv per il fast-path in _is_running) invece di spawnare
    powershell.exe -- 2026-09-30, seconda passata sullo stesso bug del
    29/9: il fast-path a PID noto aveva gia' tagliato la stragrande
    maggioranza delle scansioni (orfani GIA' trovati in precedenza), ma
    per i servizi davvero spenti (nessun PID da ricordare: voice/kiosk
    quando OFF, o un servizio mai stato avviato in questa sessione)
    _find_os_pid veniva comunque richiamata ad ogni scadenza della cache
    negativa (45s) per sempre -- l'utente continuava a vedere una
    PowerShell/conhost.exe sfarfallare periodicamente. psutil elimina la
    causa alla radice invece di allungare ancora la cache: zero
    sottoprocessi, zero finestre, qualunque sia la frequenza dei check."""
    signature = _service_signature(key)
    if signature is None:
        return None
    try:
        my_pid = os.getpid()
        for p in psutil.process_iter(["pid", "name", "cmdline"]):
            if p.info["pid"] == my_pid:
                continue  # mai auto-matchare -- questo stesso processo ha 'signature' nel suo import/env
            try:
                cmdline = p.info.get("cmdline") or []
                # Sul cmdline unito, come il fast-path in _is_running: una
                # signature puo' attraversare piu' argomenti ("ollama.exe serve")
                if signature in " ".join(cmdline):
                    return p.info["pid"]
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                continue
        return None
    except Exception:
        return None


def _is_running(key: str) -> bool:
    defn = _SERVICE_DEFS.get(key)
    if defn and defn.get("type") == "http_check":
        return _http_check(defn["check_url"])
    with _procs_lock:
        p = _procs.get(key)
        if p is not None and p.poll() is None:
            return True
    # Un orfano gia' adottato in un giro precedente: verifica il PID noto
    # con psutil (chiamata nativa in-process, nessun sottoprocesso) invece
    # di rilanciare ogni volta la scansione PowerShell di _find_os_pid --
    # vedi nota li' per il perche' (2026-09-29, finestre cmd visibili).
    known_pid = _adopted_pids.get(key)
    if known_pid is not None:
        try:
            proc = psutil.Process(known_pid)
            signature = _service_signature(key) or ""
            if signature and signature in " ".join(proc.cmdline()):
                return True
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
        # PID sparito o riassegnato a un altro processo (cmdline non
        # combacia piu') -- ricadi sulla scansione completa sotto.
        _adopted_pids.pop(key, None)
        _orphan_check_cache.pop(key, None)
    # Nessun Popen nostro vivo, nessun PID orfano gia' noto -- verifica se
    # esiste un processo orfano reale (vedi _find_os_pid). Cache breve per
    # non spammare PowerShell ad ogni heartbeat/status poll.
    now = time.monotonic()
    cached = _orphan_check_cache.get(key)
    if cached and now < cached[1]:
        return cached[0]
    pid = _find_os_pid(key)
    if pid is not None:
        print(f"[Agent] {key}: rilevato processo orfano PID={pid} (non lanciato da questa istanza dell'agent, adottato)")
        _adopted_pids[key] = pid
    alive = pid is not None
    _orphan_check_cache[key] = (alive, now + _ORPHAN_CHECK_TTL)
    return alive


def _svc_status(key: str) -> str:
    if key not in _SERVICE_DEFS:
        return "unknown"
    return "active" if _is_running(key) else "inactive"


# Webcam esclusiva (stesso principio di CAMERA_CONSUMERS/_sync_camera sopra):
# fermare un consumer non libera subito l'hardware, il driver/OS impiega un
# istante in piu' a rilasciarlo DOPO che il processo e' gia' morto per
# davvero (p.wait() gia' confermato). Trovato dal vivo 2026-09-19 (evento
# 25/9): avviare touchdesigner_yolo/herbarium subito dopo aver fermato
# yolo/mediapipe nativi dava un conflitto webcam in TD "come se il servizio
# gaia non si spegnesse in tempo" -- perche' letteralmente non faceva in
# tempo, il process kill e il rilascio hardware non sono lo stesso istante.
# Vale in ENTRAMBE le direzioni: anche tornare da un .toe che ha la webcam
# aperta a yolo/mediapipe nativi ha lo stesso identico problema, quindi
# l'insieme copre sia i consumer nativi sia i due progetti TD.
CAMERA_RELEASE_DELAY = 2.0
# touchdesigner_herbarium ESCLUSO apposta (2026-09-19, richiesto
# esplicitamente): confermato dal vivo che non tocca la webcam, resta
# sempre acceso durante l'evento 25/9 -- solo touchdesigner_yolo la apre
# davvero.
CAMERA_HOLDING_SERVICES = set(CAMERA_CONSUMERS) | {"camera", "touchdesigner_yolo"}


def _stop_conflicts(key: str):
    """Progetti TD che vanno uno alla volta sulla stessa istanza
    TouchDesigner (es. touchdesigner/touchdesigner_herbarium su OPS):
    dichiarati in "conflicts" nel manifest, fermati prima di avviarne uno
    nuovo -- stesso meccanismo gia' in minipc/tdstudio/agent.py, portato
    qui perche' prima esisteva un solo slot TD per macchina (nessun
    concetto di conflitto). Include anche i consumer camera nativi
    (yolo/mediapipe/camera, 2026-09-19) -- un progetto TD che apre la
    webcam direttamente e' in conflitto con loro tanto quanto con un altro
    progetto TD, stesso hardware esclusivo."""
    defn = _SERVICE_DEFS.get(key, {})
    stopped_camera_consumer = False
    for other in defn.get("conflicts", []):
        if other in _SERVICE_DEFS and _is_running(other):
            print(f"[Agent] {key} e' in conflitto con {other}, lo fermo prima")
            _stop_service(other)
            with _cfg_lock:
                _cfg.setdefault("services", {}).setdefault(other, {})["enabled"] = False
            if other in CAMERA_HOLDING_SERVICES:
                stopped_camera_consumer = True
    # Solo se abbiamo davvero fermato un consumer nativo (yolo/mediapipe/
    # kiosk) e non per "camera" stessa -- altrimenti si rientra in
    # _start_service("camera") mentre potremmo essere gia' dentro una sua
    # chiamata in corso (vedi guardia di rientranza in _sync_camera).
    if stopped_camera_consumer and key != "camera":
        with _cfg_lock:
            services_cfg = dict(_cfg.get("services", {}))
        _sync_camera(services_cfg)
        print(f"[Agent] Attendo {CAMERA_RELEASE_DELAY}s per il rilascio hardware della webcam...")
        time.sleep(CAMERA_RELEASE_DELAY)


def _start_service(key: str) -> bool:
    defn = _SERVICE_DEFS.get(key)
    if not defn:
        print(f"[Agent] Servizio sconosciuto: {key}")
        return False
    if defn.get("type") == "http_check":
        # Servizio gestito fuori dall'agent (es. un'app che si auto-riavvia
        # da sola: spawnare un secondo processo qui competerebbe sulla
        # stessa porta -- era il caso di Ollama fino al 2026-10-20). L'agent
        # lo espone in sola lettura al contratto Pi Manager, non ne
        # possiede il ciclo di vita.
        ok = _is_running(key)
        print(f"[Agent] {key} e' gestito esternamente, non avviabile da qui (attivo={ok})")
        return ok
    lock = _get_start_lock(key)
    if not lock.acquire(timeout=_START_LOCK_TIMEOUT):
        # Rete di sicurezza (vedi commento sopra _start_service_locks): non
        # bloccare mai per sempre, anche se la causa di fondo di una
        # contesa lunga non e' chiara -- meglio un 'enable' che fallisce e
        # si puo' ritentare che un agent intero bloccato.
        print(f"[Agent] Timeout ({_START_LOCK_TIMEOUT}s) acquisendo il lock di avvio per {key}, salto")
        return False
    try:
        if _is_running(key):
            return True
        _stop_conflicts(key)
        env = _build_env(defn.get("env_extra", {}))
        cwd = defn.get("cwd")
        # {STANZA} negli argomenti → stanza corrente (es. URL del kiosk che
        # segue il device quando viene riassegnato, come CAMERA_NAME sul Pi)
        cmd = [c.replace("{STANZA}", _cfg.get("stanza", "")) for c in defn["cmd"]]
        # check_script: false per i servizi il cui ultimo argomento non è un
        # file (es. kiosk: l'ultimo arg è un URL)
        if defn.get("check_script", True):
            script = os.path.join(cwd, cmd[-1]) if cwd else cmd[-1]
            if not os.path.exists(script):
                print(f"[Agent] File non trovato: {script}")
                return False
        print(f"[Agent] Avvio {key}: {' '.join(cmd)}")
        # CREATE_NO_WINDOW: senza, ogni sottoprocesso apre/condivide una
        # console visibile — chiuderla per errore (es. pensando fosse un
        # singolo servizio) manda un evento di chiusura a TUTTO l'albero di
        # processi (visto in produzione: chiusa una finestra "camera", morti
        # anche yolo/mediapipe/voice insieme). Con questo flag non c'e'
        # nessuna finestra da chiudere per sbaglio.
        creationflags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        # "priority" nel manifest (2026-11-11): l'agent parte da un task pianificato, che su Windows
        # gira a priorita' "sotto la normale" e la passa a tutti i figli. Per il motore audio
        # vuol dire scatti appena la macchina e' carica: "high" o "above_normal" la alzano.
        if os.name == "nt":
            creationflags |= {"high": subprocess.HIGH_PRIORITY_CLASS, "above_normal": subprocess.ABOVE_NORMAL_PRIORITY_CLASS,
                              "normal": subprocess.NORMAL_PRIORITY_CLASS}.get(defn.get("priority", ""), 0)
        with _procs_lock:
            _procs[key] = subprocess.Popen(
                cmd, cwd=cwd, env=env, creationflags=creationflags,
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT
            )
        proc = _procs[key]

        def drain(p, svc):
            for line in p.stdout:
                text = line.decode(errors='replace').rstrip()
                # collegamenti del controllo di salute (_health_loop): non vanno nel log
                if _health_ports and any(text.endswith(f":{port}") for port in _health_ports) and "collegato" in text:
                    continue
                print(f"[{svc}] {text}")
        threading.Thread(target=drain, args=(proc, key), daemon=True).start()
        return True
    finally:
        lock.release()


def _stop_service(key: str) -> bool:
    defn = _SERVICE_DEFS.get(key)
    if defn and defn.get("type") == "http_check":
        print(f"[Agent] {key} e' gestito esternamente, non fermabile da qui")
        return False
    kill_tree = bool(defn and defn.get("kill_tree"))
    with _procs_lock:
        p = _procs.get(key)
        if p is not None and p.poll() is None and kill_tree:
            # Servizi che lanciano figli propri (ollama serve -> ollama
            # runner per ogni modello caricato): terminate() chiuderebbe solo
            # il padre, lasciando i runner orfani a tenere la VRAM.
            subprocess.run(
                ["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True, timeout=8,
                creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
            )
            try:
                p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.kill()
            _procs[key] = None
            print(f"[Agent] Fermato (con figli): {key}")
            _orphan_check_cache.pop(key, None)
            return True
        if p is not None and p.poll() is None:
            # Windows non ha SIGTERM reale: terminate() manda comunque un
            # segnale gestibile ai processi Python (CTRL_BREAK non serve
            # qui, terminate() basta per i nostri script — nessun cleanup
            # complesso oltre a chiudere socket/stream, gia' gestito nei
            # finally).
            p.terminate()
            try:
                p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.kill()
            _procs[key] = None
            print(f"[Agent] Fermato: {key}")
            _orphan_check_cache.pop(key, None)
            return True
        _procs[key] = None
    # Nessun Popen nostro vivo -- ma potrebbe esserci un orfano adottato
    # (agent riavviato dopo il lancio originale) da fermare comunque,
    # altrimenti "stop" da Admin risponde OK senza chiudere nulla (bug
    # trovato dal vivo 2026-08-21, vedi _find_os_pid).
    pid = _adopted_pids.pop(key, None) or _find_os_pid(key)
    if pid is not None:
        try:
            subprocess.run(
                ["taskkill", "/PID", str(pid)] + (["/T"] if kill_tree else []) + ["/F"],
                capture_output=True, timeout=8,
                creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
            )
            print(f"[Agent] Fermato processo orfano {key} (PID={pid})")
        except Exception as e:
            print(f"[Agent] Errore fermando orfano {key} (PID={pid}): {e}")
    _orphan_check_cache.pop(key, None)
    return True


def _restart_service(key: str) -> bool:
    _stop_service(key)
    time.sleep(0.5)
    return _start_service(key)


# ── Modalita' LiveShow (vedi LIVESHOW_STOP sopra) ─────────────────────
_liveshow_lock = threading.Lock()


def _docker_exe() -> str:
    import shutil
    return shutil.which("docker") or r"C:\Program Files\Docker\Docker\resources\bin\docker.exe"


def _docker(*args, timeout: float = 60) -> tuple:
    try:
        r = subprocess.run([_docker_exe(), *args], capture_output=True, text=True, timeout=timeout,
                           creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
        return r.returncode == 0, (r.stdout or r.stderr or "").strip()
    except Exception as e:
        return False, str(e)


def _docker_running(name: str) -> bool:
    ok, out = _docker("inspect", "-f", "{{.State.Running}}", name, timeout=20)
    return ok and out == "true"


def _liveshow_state() -> dict:
    with _cfg_lock:
        ls = dict(_cfg.get("liveshow") or {})
    return {"on": bool(ls.get("on")), "since": ls.get("since"),
            "stopped": ls.get("stopped", []), "docker_stopped": ls.get("docker_stopped", []),
            "stop": LIVESHOW_STOP, "docker": LIVESHOW_DOCKER}


def _set_liveshow(on: bool):
    with _liveshow_lock:
        with _cfg_lock:
            ls = dict(_cfg.get("liveshow") or {})
        stopped = list(ls.get("stopped", [])) if ls.get("on") else []
        dstopped = list(ls.get("docker_stopped", [])) if ls.get("on") else []
        if on:
            # prima si segna lo stato (un riavvio a meta' sa cosa rimettere), poi si spegne
            for svc in LIVESHOW_STOP:
                with _cfg_lock:
                    svcs = _cfg.setdefault("services", {})
                    was = bool(svcs.get(svc, {}).get("enabled"))
                    svcs.setdefault(svc, {})["enabled"] = False
                if was and svc not in stopped:
                    stopped.append(svc)
            with _cfg_lock:
                _cfg["liveshow"] = {"on": True, "since": ls.get("since") if ls.get("on") else datetime.now().isoformat(timespec="seconds"),
                                    "stopped": stopped, "docker_stopped": dstopped}
                _sync_camera(_cfg["services"])
            save_config(_cfg)
            for svc in LIVESHOW_STOP:
                if _is_running(svc):
                    print(f"[LiveShow] spengo {svc}")
                    _stop_service(svc)
            for c in LIVESHOW_DOCKER:
                if _docker_running(c):
                    ok, out = _docker("stop", c)
                    print(f"[LiveShow] docker stop {c}: {'ok' if ok else out}")
                    if ok and c not in dstopped:
                        dstopped.append(c)
            with _cfg_lock:
                _cfg["liveshow"]["docker_stopped"] = dstopped
            save_config(_cfg)
            print(f"[LiveShow] ACCESA: spenti {stopped or '-'}, container {dstopped or '-'}")
        else:
            with _cfg_lock:
                for svc in stopped:
                    _cfg.setdefault("services", {}).setdefault(svc, {})["enabled"] = True
                _cfg["liveshow"] = {"on": False}
                _sync_camera(_cfg["services"])
            save_config(_cfg)
            for c in dstopped:
                ok, out = _docker("start", c)
                print(f"[LiveShow] docker start {c}: {'ok' if ok else out}")
            for svc in stopped:
                print(f"[LiveShow] riaccendo {svc}")
                _start_service(svc)
            print(f"[LiveShow] SPENTA: riaccesi {stopped or '-'}, container {dstopped or '-'}")


def _liveshow_on_boot():
    """LiveShow accesa al riavvio dell'agent: i servizi sono gia' 'spenti' nella config, i container
    pero' possono essere ripartiti (Docker riavviato): si rifermano."""
    st = _liveshow_state()
    if not st["on"]:
        return
    print(f"[LiveShow] accesa dal {st['since']}")
    for c in st["docker_stopped"]:
        if _docker_running(c):
            ok, out = _docker("stop", c)
            print(f"[LiveShow] docker stop {c} (riavvio): {'ok' if ok else out}")


# ── Camera come dipendenza ref-contata di yolo/mediapipe ──────────────
# Stessa logica di pi/agent/agent.py (CAMERA_CONSUMERS/_sync_camera): la
# webcam e' esclusiva (vedi ops/memory/ops-test-risultati.md), quindi non va
# mai abilitata/disabilitata direttamente ma solo come effetto collaterale di
# yolo/mediapipe che ne hanno bisogno.
def _camera_consumers_active(services_cfg: dict) -> int:
    return sum(1 for k in CAMERA_CONSUMERS if services_cfg.get(k, {}).get("enabled", False))


_syncing_camera = False  # guardia di rientranza, vedi commento sotto


def _sync_camera(services_cfg: dict):
    """Guardia di rientranza (2026-09-19, bug reale trovato dal vivo):
    _stop_conflicts() ora chiama questa funzione, e questa puo' chiamare
    _start_service("camera"), che a sua volta chiama SEMPRE _stop_conflicts()
    all'inizio -- se "camera" e' ancora need=True/running=False mentre siamo
    DENTRO la stessa catena di chiamate (es. il primo _start_service("camera")
    non ha ancora fatto in tempo a registrare il processo appena lanciato),
    si rientra qui all'infinito fino a RecursionError, mai risolto dallo
    stato reale perche' la catena non torna mai al chiamante originale per
    aggiornarlo. Con questa guardia, un rientro durante una sincronizzazione
    gia' in corso è semplicemente ignorato: la sincronizzazione esterna
    (quella gia' in volo) vede comunque lo stato giusto una volta che i suoi
    stessi _start_service/_stop_service ritornano."""
    global _syncing_camera
    if "camera" not in _SERVICE_DEFS or _syncing_camera:
        return
    _syncing_camera = True
    try:
        need = _camera_consumers_active(services_cfg) > 0
        running = _is_running("camera")
        if need and not running:
            _start_service("camera")
        elif not need and running:
            _stop_service("camera")
    finally:
        _syncing_camera = False


# ── MQTT ──────────────────────────────────────────────────────────────
def _notify_telegram(text: str):
    """Stesso topic/pattern gia' in produzione per gli alert TD
    (osc_bridge.py TDDeviceRegistry._notify()) — un publish su
    gaia/notify/telegram, consumato dal dispatcher Telegram esistente."""
    if not _mqtt:
        return
    try:
        _mqtt.publish("gaia/notify/telegram", json.dumps({"text": text}))
    except Exception as e:
        print(f"[Agent] Errore notifica Telegram: {e}")


def _do_shutdown(reason: str):
    """Unico punto che spegne davvero la macchina — usato sia dal comando
    MQTT diretto sia dal trigger programmato (_watchdog_loop) cosi' i due
    percorsi non duplicano la stessa subprocess.run e restano coerenti."""
    print(f"[Agent] Shutdown ({reason}) — eseguo tra 5s.")
    _notify_telegram(f"🔌 Shutdown ({reason}) su {MACHINE_ROLE}:{_cfg.get('device_id')} — in corso.")
    subprocess.run(["shutdown", "/s", "/t", "5"],
                    creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)


def _publish_status():
    with _cfg_lock:
        device_id   = _cfg.get("device_id")
        stanza      = _cfg.get("stanza")
        name        = _cfg.get("name", stanza)
        svc_cfg     = _cfg.get("services", {})
        shutdown_at = _cfg.get("shutdown_at")
        watchdog    = _cfg.get("watchdog", WATCHDOG_DEFAULT)
        osc_landmarks = _cfg.get("osc_landmarks", OSC_LANDMARKS_DEFAULT)

    services = {k: _svc_status(k) for k in _SERVICE_DEFS}

    payload = {
        "device_id":    device_id,
        "name":         name,
        "stanza":       stanza,
        "role":         MACHINE_ROLE,
        "ip":           _get_ip(),
        "tailscale_ip": net_resolve.local_tailscale_ip(),
        "internet":     net_resolve.has_internet(),
        "capabilities": detect_capabilities(),
        "services":     services,
        "config":       svc_cfg,
        "shutdown_at":  shutdown_at,
        "watchdog":     watchdog,
        "liveshow":     {k: v for k, v in _liveshow_state().items() if k in ("on", "since", "stopped")},
        "osc_landmarks": osc_landmarks,
        "uptime":       _get_uptime(),
        "ts":           int(time.time() * 1000),
    }
    _mqtt.publish(f"gaia/device/{device_id}/status", json.dumps(payload), retain=True)
    _publish_profile(payload)


def _publish_profile(status_payload: dict):
    """Profilo semantico retained (docs/gaia-semantico.md): capability +
    servizi CON endpoint."""
    device_id = status_payload.get("device_id")
    stanza    = status_payload.get("stanza", "")
    ip        = status_payload.get("ip", "")
    services = {}
    for key in _SERVICE_DEFS:
        services[key] = {
            "state": _svc_status(key),
            "endpoints": _service_endpoints(key, stanza, ip),
        }
    profile = {
        "device_id":    device_id,
        "role":         MACHINE_ROLE,
        "room":         stanza,
        "ip":           ip,
        "tailscale_ip": status_payload.get("tailscale_ip"),
        "internet":     status_payload.get("internet"),
        "capabilities": status_payload.get("capabilities", {}),
        "services":     services,
        "sw_version":   "1.0.2",
        "ts":           int(time.time() * 1000),
    }
    _mqtt.publish(f"gaia/devices/{device_id}/profile",
                  json.dumps(profile), retain=True)


def _on_connect(client, userdata, flags, reason_code, properties=None):
    global _mqtt_connected
    if reason_code == 0:
        _mqtt_connected = True
        with _cfg_lock:
            device_id = _cfg.get("device_id")
        client.subscribe(f"gaia/device/{device_id}/command")
        client.subscribe("gaia/device/all/command")
        print(f"[MQTT] Connesso — device_id: {device_id}")
        _publish_status()
    else:
        print(f"[MQTT] Connessione fallita rc={reason_code}")


def _on_disconnect(client, userdata, disconnect_flags, reason_code, properties=None):
    global _mqtt_connected, _last_disconnect_ts
    was_connected = _mqtt_connected
    _mqtt_connected = False
    if was_connected:
        _last_disconnect_ts = time.time()
    if reason_code != 0:
        print(f"[MQTT] Disconnesso (rc={reason_code})")


def _maybe_rediscover():
    """Chiamata ad ogni giro del loop principale in main() -- vedi commento
    sopra RECOVERY_THRESHOLD. No-op quasi sempre (early return)."""
    global _next_rediscovery_ts, MQTT_HOST, MQTT_PORT
    if _mqtt_connected or _mqtt is None:
        return
    now = time.time()
    if now - _last_disconnect_ts < RECOVERY_THRESHOLD or now < _next_rediscovery_ts:
        return
    _next_rediscovery_ts = now + RECOVERY_THRESHOLD
    print(f"[Agent] Disconnesso da oltre {RECOVERY_THRESHOLD}s, ri-eseguo discovery...")
    try:
        info = discovery.discover(cached_host=MQTT_HOST)
    except Exception as e:
        print(f"[Agent] Ri-discovery fallita: {e}")
        return
    if info and info.get("mqtt_host") and info["mqtt_host"] != MQTT_HOST:
        print(f"[Agent] Nuovo host trovato: {info['mqtt_host']} (era {MQTT_HOST})")
        MQTT_HOST = info["mqtt_host"]
        MQTT_PORT = int(info.get("mqtt_port", MQTT_PORT))
        try:
            _mqtt.connect_async(MQTT_HOST, MQTT_PORT, 60)
        except Exception as e:
            print(f"[Agent] connect_async fallita: {e}")
    else:
        print("[Agent] Ri-discovery: nessun host migliore trovato, continuo a ritentare quello attuale")


def _on_message(client, userdata, msg):
    try:
        cmd = json.loads(msg.payload)
        threading.Thread(target=_safe_handle_command, args=(cmd,), daemon=True).start()
    except Exception as e:
        print(f"[MQTT] Errore parsing: {e}")


def _safe_handle_command(cmd: dict):
    try:
        _handle_command(cmd)
    except Exception as e:
        print(f"[Agent] Errore gestendo comando {cmd}: {e}")


def _handle_command(cmd: dict):
    action  = cmd.get("action", "")
    service = cmd.get("service", "")
    print(f"[Agent] Comando: {cmd}")

    if action == "enable" and service:
        ok = _start_service(service)
        if ok:
            with _cfg_lock:
                _cfg.setdefault("services", {}).setdefault(service, {})["enabled"] = True
                if service in CAMERA_CONSUMERS:
                    _sync_camera(_cfg["services"])
            save_config(_cfg)

    elif action == "disable" and service:
        # prima "spento", poi stop: altrimenti il watchdog veloce (ogni secondo) lo vede acceso e
        # caduto tra lo stop e il salvataggio, e lo rilancia
        with _cfg_lock:
            _cfg.setdefault("services", {}).setdefault(service, {})["enabled"] = False
        _stop_service(service)
        with _cfg_lock:
            if service in CAMERA_CONSUMERS:
                _sync_camera(_cfg["services"])
        save_config(_cfg)

    elif action == "restart" and service:
        _restart_service(service)

    elif action == "liveshow":
        _set_liveshow(bool(cmd.get("value", cmd.get("on", True))))

    elif action == "set_config":
        stanza_changed = False
        with _cfg_lock:
            if "stanza" in cmd and cmd["stanza"] != _cfg.get("stanza"):
                _cfg["stanza"] = cmd["stanza"]
                stanza_changed = True
            if "name" in cmd:
                _cfg["name"] = cmd["name"]
            if "shutdown_at" in cmd:
                val = cmd["shutdown_at"]
                if val in (None, ""):
                    _cfg["shutdown_at"] = None
                elif isinstance(val, str) and re.fullmatch(r"([01]\d|2[0-3]):[0-5]\d", val):
                    _cfg["shutdown_at"] = val
                else:
                    print(f"[Agent] shutdown_at non valido (atteso HH:MM o null): {val!r}, ignorato")
            if "watchdog" in cmd:
                # Live, nessun redeploy/restart necessario -- vedi commento
                # su WATCHDOG_DEFAULT. Per una macchina che passa da
                # presidiata a non presidiata (es. portatile di test).
                _cfg["watchdog"] = bool(cmd["watchdog"])
                print(f"[Agent] watchdog impostato a {_cfg['watchdog']}")
            if "osc_landmarks" in cmd:
                osc_landmarks_changed = bool(cmd["osc_landmarks"]) != _cfg.get("osc_landmarks", OSC_LANDMARKS_DEFAULT)
                _cfg["osc_landmarks"] = bool(cmd["osc_landmarks"])
                print(f"[Agent] osc_landmarks impostato a {_cfg['osc_landmarks']}")
            else:
                osc_landmarks_changed = False
            if "services" in cmd:
                for svc, val in cmd["services"].items():
                    if svc == "camera":
                        continue  # gestita solo via ref-count, mai a mano
                    enabled = val if isinstance(val, bool) else val.get("enabled", False)
                    _cfg.setdefault("services", {}).setdefault(svc, {})["enabled"] = enabled
                    if enabled:
                        _start_service(svc)
                    else:
                        _stop_service(svc)
                _sync_camera(_cfg["services"])
        save_config(_cfg)
        if osc_landmarks_changed and "mediapipe" in _SERVICE_DEFS:
            # OPS non ha un file conf esterno come Pi/Core (Windows,
            # env passato direttamente al Popen) -- si muta l'env_extra
            # IN MEMORIA cosi' il prossimo _start_service/_restart_service
            # lo raccoglie subito via _build_env.
            _SERVICE_DEFS["mediapipe"].setdefault("env_extra", {})["OSC_LANDMARKS"] = \
                "1" if _cfg["osc_landmarks"] else "0"
            if _is_running("mediapipe"):
                print(f"[Agent] Riavvio mediapipe per applicare osc_landmarks={_cfg['osc_landmarks']}")
                _restart_service("mediapipe")
        if stanza_changed:
            for key in list(_SERVICE_DEFS.keys()):
                if _is_running(key):
                    print(f"[Agent] Riavvio {key} per cambio stanza")
                    _restart_service(key)

    elif action == "status":
        pass

    elif action == "ota_update":
        threading.Thread(
            target=_ota_update,
            args=(service, cmd.get("url", ""), cmd.get("md5", ""), cmd.get("filename", "")),
            daemon=True
        ).start()
        return

    elif action == "reboot":
        # Contratto agent Windows: reboot/shutdown via MQTT/Pi Manager/
        # Telegram su QUALSIASI macchina Windows (prima "reboot" era
        # ignorato apposta su OPS, "non e' un Pi headless" — richiesto
        # esplicitamente in seguito, vedi docs/agent-windows-contract.md).
        print("[Agent] Reboot richiesto via MQTT — eseguo tra 5s.")
        _notify_telegram(f"🔄 Reboot richiesto da remoto su {MACHINE_ROLE}:{_cfg.get('device_id')} — in corso.")
        subprocess.run(["shutdown", "/r", "/t", "5"],
                       creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
        return

    elif action == "shutdown":
        _do_shutdown("richiesto da remoto")
        return

    else:
        print(f"[Agent] Azione sconosciuta: {action}")

    _publish_status()


def _ota_update(service_key: str, url: str, md5_expected: str, filename: str):
    defn = _SERVICE_DEFS.get(service_key)
    if not defn or not url:
        print("[OTA] Parametri mancanti")
        _publish_status()
        return

    fname = filename or url.split("/")[-1]
    dest  = os.path.join(defn["cwd"], fname)
    tmp   = dest + ".ota_tmp"

    print(f"[OTA] Download {url} -> {dest}")
    try:
        urllib.request.urlretrieve(url, tmp)
        if md5_expected:
            with open(tmp, "rb") as f:
                actual = hashlib.md5(f.read()).hexdigest()
            if actual != md5_expected:
                print(f"[OTA] MD5 mismatch: {actual} != {md5_expected}")
                os.remove(tmp)
                _publish_status()
                return
        os.replace(tmp, dest)
        print(f"[OTA] OK {dest}")
        _restart_service(service_key)
    except Exception as e:
        print(f"[OTA] Errore: {e}")
        if os.path.exists(tmp):
            os.remove(tmp)

    _publish_status()


# ── Watchdog (sempre in esecuzione, si auto-disabilita se _cfg["watchdog"]
# e' falso -- vedi WATCHDOG_DEFAULT/set_config) ─────────────────────────
def _watchdog_loop():
    """Sempre in esecuzione (avviato incondizionatamente da main()) --
    gestisce shutdown_at ad ogni giro (indipendente dal resto) e, SOLO se
    _cfg["watchdog"] e' vero in quel momento (live, vedi set_config e
    WATCHDOG_DEFAULT sopra), riavvia da solo un servizio "enabled" che
    risulta caduto, non solo su comando MQTT esplicito. Ritenta A
    OLTRANZA -- mai un reboot automatico dell'intera macchina. Dopo
    WATCHDOG_ALERT_AFTER fallimenti CONSECUTIVI per lo stesso servizio, un
    solo alert Telegram (non uno ad ogni giro) finche' non recupera."""
    global _last_scheduled_shutdown_date
    while _running:
        time.sleep(WATCHDOG_INTERVAL)
        with _cfg_lock:
            services    = dict(_cfg.get("services", {}))
            shutdown_at = _cfg.get("shutdown_at")
            watchdog_on = _cfg.get("watchdog", WATCHDOG_DEFAULT)
        if shutdown_at:
            now = datetime.now()
            today = now.strftime("%Y-%m-%d")
            if now.strftime("%H:%M") == shutdown_at and _last_scheduled_shutdown_date != today:
                _last_scheduled_shutdown_date = today
                _do_shutdown(f"programmato {shutdown_at}")
        if not watchdog_on:
            continue
        for key, scfg in services.items():
            if key == "camera":
                continue  # gestita solo via ref-count (_sync_camera), mai dal watchdog
            if _SERVICE_DEFS.get(key, {}).get("watchdog_fast"):
                continue  # ci pensa _watchdog_fast_loop, ogni secondo
            if not scfg.get("enabled"):
                _watchdog_fail_counts.pop(key, None)
                _watchdog_alerted.discard(key)
                continue
            if _is_running(key):
                if _watchdog_fail_counts.pop(key, None):
                    print(f"[Watchdog] {key}: recuperato")
                    if key in _watchdog_alerted:
                        _watchdog_alerted.discard(key)
                        _notify_telegram(f"✅ \"{key}\" di nuovo attivo su {_cfg.get('device_id')}.")
                continue
            fails = _watchdog_fail_counts.get(key, 0) + 1
            _watchdog_fail_counts[key] = fails
            print(f"[Watchdog] {key}: caduto (fallimento #{fails}), riavvio...")
            _restart_service(key)
            if fails >= WATCHDOG_ALERT_AFTER and key not in _watchdog_alerted:
                _watchdog_alerted.add(key)
                _notify_telegram(
                    f"⚠️ \"{key}\" non riparte da {fails} tentativi consecutivi "
                    f"su {_cfg.get('device_id')} — il watchdog continua a ritentare."
                )
        _publish_status()


def _watchdog_fast_loop():
    """Come _watchdog_loop ma ogni WATCHDOG_FAST_INTERVAL secondi e solo per i servizi con
    "watchdog_fast" nel manifest. Il controllo costa poco: per un processo lanciato dall'agent e'
    un poll() del Popen, per uno adottato un psutil sul PID noto."""
    while _running:
        time.sleep(WATCHDOG_FAST_INTERVAL)
        with _cfg_lock:
            services    = dict(_cfg.get("services", {}))
            watchdog_on = _cfg.get("watchdog", WATCHDOG_DEFAULT)
        if not watchdog_on:
            continue
        for key, defn in _SERVICE_DEFS.items():
            if not defn.get("watchdog_fast") or not services.get(key, {}).get("enabled"):
                continue
            if _is_running(key):
                if _watchdog_fail_counts.pop(key, None):
                    print(f"[Watchdog veloce] {key}: recuperato")
                    if key in _watchdog_alerted:
                        _watchdog_alerted.discard(key)
                        _notify_telegram(f"✅ \"{key}\" di nuovo attivo su {_cfg.get('device_id')}.")
                continue
            fails = _watchdog_fail_counts.get(key, 0) + 1
            _watchdog_fail_counts[key] = fails
            print(f"[Watchdog veloce] {key}: caduto (fallimento #{fails}), riavvio...")
            # il processo e' appena risultato morto: niente stop (cercherebbe l'orfano con PowerShell,
            # 1-2 s) ne' attesa, si rilancia subito
            with _procs_lock:
                _procs[key] = None
            _adopted_pids.pop(key, None)
            _orphan_check_cache[key] = (False, time.monotonic() + 2.0)
            _start_service(key)
            if fails >= WATCHDOG_ALERT_AFTER and key not in _watchdog_alerted:
                _watchdog_alerted.add(key)
                _notify_telegram(f"⚠️ \"{key}\" non riparte da {fails} tentativi consecutivi su {_cfg.get('device_id')} — il watchdog continua a ritentare.")
            # un servizio che non riparte non va rilanciato ogni secondo all'infinito
            if fails >= 3:
                time.sleep(min(30, 2 * fails))


# ── Controllo di salute dei motori (4/12/2026) ─────────────────────────
# Un processo vivo ma bloccato (motore audio il 4/12: thread tutti in attesa, nessuno stato alla
# Console per minuti) per il watchdog "gira" e non si tocca. Per i servizi con "health_ws" nel
# manifest ({"url": "ws://127.0.0.1:8790", "timeout": 3, "fails": 3, "grace": 20}) ogni
# HEALTH_INTERVAL secondi ci si collega al WebSocket e si aspetta un messaggio: dopo "fails"
# controlli falliti di fila si salva un minidump del processo (per capire dove si e' bloccato) e
# si riavvia il servizio. Vale anche con watchdog spento: un motore bloccato non e' uno chiuso a mano.
HEALTH_INTERVAL = 5.0
HEALTH_DUMPS_DIR = os.path.join(_DIR, "dumps")
HEALTH_DUMPS_KEEP = 3
_health_fails: dict = {}
_health_seen_at: dict = {}   # key -> monotonic della prima volta visto acceso (periodo di grazia)
_health_ports: list = []     # porte locali degli ultimi controlli: le loro righe "collegato" non si stampano


def _remember_health_port(port: int):
    _health_ports.append(port)
    del _health_ports[:-8]


def _ws_alive(url: str, timeout: float) -> bool:
    """Collegamento WebSocket minimo (niente librerie): handshake, poi almeno un byte di messaggio
    entro timeout. I motori mandano lo stato da soli piu' volte al secondo."""
    m = re.match(r"ws://([^:/]+):(\d+)(/.*)?$", url)
    if not m:
        return True
    host, port, path = m.group(1), int(m.group(2)), m.group(3) or "/"
    try:
        with socket.create_connection((host, port), timeout=timeout) as s:
            s.settimeout(timeout)
            _remember_health_port(s.getsockname()[1])
            # chiave di 16 byte casuali in base64 (RFC 6455): i motori rifiutano le altre
            key = base64.b64encode(os.urandom(16)).decode()
            s.sendall((f"GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUpgrade: websocket\r\n"
                       f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
            buf = b""
            while b"\r\n\r\n" not in buf:
                chunk = s.recv(4096)
                if not chunk:
                    return False
                buf += chunk
            if b" 101 " not in buf.split(b"\r\n", 1)[0]:
                return False
            rest = buf.split(b"\r\n\r\n", 1)[1]
            return bool(rest) or bool(s.recv(64))
    except OSError:
        return False


def _health_pid(key: str) -> int | None:
    with _procs_lock:
        p = _procs.get(key)
        if p is not None and p.poll() is None:
            # cmd lanciato direttamente (niente shell): il PID del Popen e' il motore
            return p.pid
    return _adopted_pids.get(key) or _find_os_pid(key)


def _write_minidump(key: str, pid: int) -> str | None:
    """Minidump con memoria completa (MiniDumpWriteDump di dbghelp) + copia di .exe e .pdb accanto,
    perche' una ricompilazione li sovrascrive. Si tengono gli ultimi HEALTH_DUMPS_KEEP."""
    import ctypes
    from ctypes import wintypes
    try:
        os.makedirs(HEALTH_DUMPS_DIR, exist_ok=True)
        stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
        base = os.path.join(HEALTH_DUMPS_DIR, f"{key}-{stamp}")
        k32, dbg = ctypes.windll.kernel32, ctypes.windll.dbghelp
        k32.OpenProcess.restype = wintypes.HANDLE
        h = k32.OpenProcess(0x0400 | 0x0010, False, pid)  # QUERY_INFORMATION | VM_READ
        if not h:
            print(f"[Salute] {key}: OpenProcess({pid}) fallito ({ctypes.GetLastError()})")
            return None
        try:
            with open(base + ".dmp", "wb") as f:
                hf = msvcrt.get_osfhandle(f.fileno())
                # MiniDumpWithFullMemory | MiniDumpWithHandleData | MiniDumpWithThreadInfo
                ok = dbg.MiniDumpWriteDump(wintypes.HANDLE(h), pid, wintypes.HANDLE(hf), 0x2 | 0x4 | 0x1000, None, None, None)
        finally:
            k32.CloseHandle(wintypes.HANDLE(h))
        if not ok:
            print(f"[Salute] {key}: MiniDumpWriteDump fallito ({ctypes.GetLastError()})")
            return None
        try:
            exe = psutil.Process(pid).exe()
            import shutil
            shutil.copy2(exe, base + ".exe")
            pdb = os.path.join(os.path.dirname(exe), os.path.basename(exe)[:-4].replace("-", "_") + ".pdb")
            if os.path.exists(pdb):
                shutil.copy2(pdb, base + ".pdb")
        except Exception as e:
            print(f"[Salute] {key}: copia di exe/pdb non riuscita: {e}")
        # solo gli ultimi dump di questo servizio
        mine = sorted(n for n in os.listdir(HEALTH_DUMPS_DIR) if n.startswith(key + "-") and n.endswith(".dmp"))
        for old in mine[:-HEALTH_DUMPS_KEEP]:
            for ext in (".dmp", ".exe", ".pdb"):
                try:
                    os.remove(os.path.join(HEALTH_DUMPS_DIR, old[:-4] + ext))
                except OSError:
                    pass
        return base + ".dmp"
    except Exception as e:
        print(f"[Salute] {key}: minidump non riuscito: {e}")
        return None


def _health_loop():
    while _running:
        time.sleep(HEALTH_INTERVAL)
        with _cfg_lock:
            services = dict(_cfg.get("services", {}))
        for key, defn in _SERVICE_DEFS.items():
            hc = defn.get("health_ws")
            if not hc or not services.get(key, {}).get("enabled") or not _is_running(key):
                _health_fails.pop(key, None)
                _health_seen_at.pop(key, None)
                continue
            now = time.monotonic()
            seen = _health_seen_at.setdefault(key, now)
            if now - seen < float(hc.get("grace", 20)):
                continue
            if _ws_alive(hc["url"], float(hc.get("timeout", 3))):
                if _health_fails.pop(key, None):
                    print(f"[Salute] {key}: risponde di nuovo")
                continue
            fails = _health_fails.get(key, 0) + 1
            _health_fails[key] = fails
            print(f"[Salute] {key}: nessuna risposta da {hc['url']} (#{fails})")
            if fails < int(hc.get("fails", 3)):
                continue
            pid = _health_pid(key)
            dump = _write_minidump(key, pid) if pid else None
            print(f"[Salute] {key}: bloccato, riavvio" + (f" (dump {dump})" if dump else ""))
            _restart_service(key)
            _health_fails.pop(key, None)
            _health_seen_at.pop(key, None)
            _notify_telegram(f"⚠️ \"{key}\" bloccato su {_cfg.get('device_id')}: riavviato" + (" (dump salvato)" if dump else "") + ".")


# ── Apply initial config ──────────────────────────────────────────────
def apply_initial_config():
    with _cfg_lock:
        services = _cfg.get("services", {})
    for svc, scfg in services.items():
        if scfg.get("enabled"):
            print(f"[Agent] Avvio iniziale: {svc}")
            _start_service(svc)
    _sync_camera(services)


# ── Helpers ───────────────────────────────────────────────────────────
def _get_ip() -> str:
    # Preferisce l'IP della porta LAN dedicata (GAIA_DHCP_IFACE, default
    # "Ethernet" -- stessa convenzione di ops/dhcp/dhcp_server.py) invece
    # del trucco "connetti un socket UDP verso 8.8.8.8 e leggi
    # getsockname()": quel trucco restituisce l'interfaccia con la
    # DEFAULT GATEWAY, che su OPS è deliberatamente il WiFi (Ethernet è
    # 'never-default', per non competere con la rotta internet — vedi
    # ops/dhcp/gaia_lan_activate.ps1). Risultato trovato dal vivo
    # 2026-10-15: OPS si autoannunciava con l'IP WiFi (irraggiungibile da
    # chi è solo sulla LAN) invece di quello Ethernet vero -- e lo
    # faceva ANCHE col WiFi momentaneamente disconnesso, perché Windows
    # lascia la sua configurazione IP assegnata all'adattatore oltre la
    # perdita del link fisico.
    iface = os.getenv("GAIA_DHCP_IFACE", "Ethernet")
    if os.name == "nt":
        try:
            r = subprocess.run(
                ["powershell", "-NoProfile", "-Command",
                 f"(Get-NetIPAddress -InterfaceAlias '{iface}' -AddressFamily IPv4 "
                 f"-ErrorAction SilentlyContinue).IPAddress"],
                capture_output=True, text=True, timeout=5,
                creationflags=subprocess.CREATE_NO_WINDOW)
            ip = r.stdout.strip().splitlines()[0] if r.stdout.strip() else ""
            if ip:
                return ip
        except Exception:
            pass
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect(("8.8.8.8", 80))
            return s.getsockname()[0]
    except Exception:
        return "?"


def _get_uptime() -> int:
    # Niente /proc/uptime su Windows: uptime del processo agent stesso
    # (non del sistema operativo) — sufficiente per il pannello Pi Manager,
    # che lo usa solo come indicatore "da quanto e' vivo il device".
    return int(time.monotonic() - _start_ts)


def _handle_signal(sig, frame):
    global _running
    _running = False
    print("\n[Agent] Shutdown — fermo i servizi...")
    for key in list(_SERVICE_DEFS.keys()):
        if _is_running(key):
            _stop_service(key)


signal.signal(signal.SIGTERM, _handle_signal)
signal.signal(signal.SIGINT,  _handle_signal)


# ── Main ──────────────────────────────────────────────────────────────
def _page_services() -> list:
    return [k for k in _SERVICE_DEFS if k != "camera"]  # la camera la gestisce il ref-count


def _page_status() -> dict:
    with _cfg_lock:
        svc_cfg = dict(_cfg.get("services", {}))
        watchdog = _cfg.get("watchdog", WATCHDOG_DEFAULT)
    services = [{"name": k, "enabled": bool(svc_cfg.get(k, {}).get("enabled")),
                 "running": _svc_status(k) == "active"} for k in _page_services()]
    services.sort(key=lambda s: not (s["enabled"] or s["running"]))
    return {"id": _cfg["device_id"], "mqtt": f"{MQTT_HOST}:{MQTT_PORT}",
            "connected": bool(_mqtt and _mqtt.is_connected()), "watchdog": watchdog, "services": services,
            "liveshow": _liveshow_state()}


def _start_control_page():
    """Pagina locale dei servizi (control_page.py): http://127.0.0.1:8796/"""
    port = os.getenv("AGENT_PAGE_PORT", "8796")
    if port.lower() == "off":
        return
    control_page.start(int(port), _page_status, _safe_handle_command, _page_services)


def main():
    global _cfg, _mqtt, MQTT_HOST

    _acquire_lock()
    _cfg = load_config()
    print(f"[GAIA OPS Agent] device_id : {_cfg['device_id']}")
    print(f"[GAIA OPS Agent] stanza    : {_cfg['stanza']}")
    print(f"[GAIA OPS Agent] role      : {MACHINE_ROLE}")
    print(f"[GAIA OPS Agent] watchdog  : {_cfg.get('watchdog', WATCHDOG_DEFAULT)} (live, set_config per cambiare)")

    # Discovery PRIMA di tutto -- no-op quasi ovunque (cache/broadcast/mDNS
    # trovano Core sulla LAN in un attimo), ma copre anche OPS ora: se l'IP
    # LAN di Core cambiasse, l'agent lo ritrova da solo invece di restare
    # puntato su un host morto (vedi commento su RECOVERY_THRESHOLD sopra).
    #
    # Un MQTT_HOST esplicito da env O da mqtt_override.json (vedi commento
    # sopra MQTT_OVERRIDE_FILE) mantiene la priorità -- senza, un broker
    # alternativo voluto apposta (es. "Gaia Portable" su OPS, 2026-10-13)
    # verrebbe riscritto dalla discovery quasi subito, perché questa trova
    # comunque Core sulla stessa LAN e lo considera "quello giusto".
    if "MQTT_HOST" not in os.environ and not _mqtt_override.get("mqtt_host"):
        info = discovery.discover(cached_host=MQTT_HOST)
        if info and info.get("mqtt_host") and info["mqtt_host"] != MQTT_HOST:
            print(f"[GAIA OPS Agent] Gaia Core trovato: {info['mqtt_host']} (default era {MQTT_HOST})")
            MQTT_HOST = info["mqtt_host"]

    print(f"[GAIA OPS Agent] MQTT      : {MQTT_HOST}:{MQTT_PORT}")
    print(f"[GAIA OPS Agent] Servizi   : {list(_SERVICE_DEFS.keys())}")

    apply_initial_config()

    _mqtt = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, client_id=f"gaia-ops-agent-{_cfg['device_id']}")
    _mqtt.on_connect = _on_connect
    _mqtt.on_disconnect = _on_disconnect
    _mqtt.on_message = _on_message
    _mqtt.reconnect_delay_set(min_delay=2, max_delay=30)

    # AtLogOn può scattare prima che la rete/Tailscale sia pronta a
    # raggiungere il Core: niente retry qui = crash del processo intero
    # (visto il 2026-07-09, servizi già avviati restati orfani). Riprova
    # con backoff invece di morire al primo tentativo fallito.
    backoff = 5
    while _running:
        try:
            _mqtt.connect(MQTT_HOST, MQTT_PORT, 60)
            break
        except OSError as e:
            print(f"[GAIA OPS Agent] Connessione MQTT fallita ({e}), riprovo tra {backoff}s")
            time.sleep(backoff)
            backoff = min(backoff * 2, 60)
    if not _running:
        return
    _mqtt.loop_start()

    # Sempre avviato -- il thread stesso controlla _cfg["watchdog"] ad ogni
    # giro (live, vedi WATCHDOG_DEFAULT sopra) invece di essere condizionato
    # da una costante fissata all'avvio: cosi' watchdog on/off si puo'
    # cambiare via set_config senza un redeploy/restart dell'agent.
    threading.Thread(target=_watchdog_loop, daemon=True).start()
    threading.Thread(target=_watchdog_fast_loop, daemon=True).start()
    threading.Thread(target=_health_loop, daemon=True).start()
    _start_control_page()
    threading.Thread(target=_liveshow_on_boot, daemon=True).start()

    last_hb = 0
    while _running:
        if time.time() - last_hb >= HEARTBEAT_INTERVAL:
            _publish_status()
            last_hb = time.time()
        _maybe_rediscover()
        time.sleep(1)

    _mqtt.loop_stop()
    _mqtt.disconnect()
    print("[GAIA OPS Agent] Terminato.")


if __name__ == "__main__":
    main()
