"""Pagina locale dei servizi dell'agent (7/12/2026): http://127.0.0.1:8796/

Stessa idea della pagina dell'avviatore Gaia Show (host/host.js, porta 8797), per le macchine dove
i servizi li tiene su l'agent (touring, OPS): elenco con stato e accendi / spegni / riavvia.
Solo da questa macchina: ascolta su 127.0.0.1 e rifiuta i POST con un'origine che non sia locale.
Sopra l'elenco l'interruttore della modalita' LiveShow (POST /liveshow {on}).
I comandi passano dalla stessa strada di quelli MQTT (handle_command), cosi' agent_config.json
resta aggiornato.

AGENT_PAGE_PORT cambia la porta, "off" la spegne.
"""
import json
import re
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

_ORIGIN_OK = re.compile(r"^https?://(127\.0\.0\.1|localhost)(:\d+)?$")

PAGE = """<!doctype html><meta charset="utf-8"><title>Gaia agent - servizi</title>
<style>body{font:14px system-ui;background:#0b0d10;color:#dde;margin:24px}table{border-collapse:collapse}
td,th{padding:6px 12px;border-bottom:1px solid #222;text-align:left}.ok{color:#4fd18b}.no{color:#ff6b5e}.dim{color:#778}
button{background:#1b2230;color:#dde;border:1px solid #334;border-radius:4px;padding:4px 10px;cursor:pointer}
button:disabled{opacity:.4}label{color:#889;font-size:13px}
#ls{margin:0 0 16px;padding:10px 14px;border:1px solid #334;border-radius:6px;max-width:640px}
#ls.on{border-color:#ff9f43;background:#2a1d0b}#ls b{font-size:15px}#ls.on b{color:#ff9f43}#ls button{margin-left:12px}</style>
<h2 id=t>Gaia agent</h2><p class=dim id=b></p>
<div id=ls><b id=lsT>LiveShow</b><button id=lsB></button><div class=dim id=lsD></div></div>
<label><input type=checkbox id=all> mostra anche i servizi spenti che questa macchina non usa</label>
<table id=s></table>
<script>
let busy={};
async function act(a,n){if((a==='disable'||a==='restart')&&!confirm((a==='disable'?'Spegnere ':'Riavviare ')+n+'?'))return;
busy[n]=1;load();try{await fetch('/service',{method:'POST',body:JSON.stringify({action:a,name:n})})}finally{setTimeout(()=>{delete busy[n];load()},1500)}}
let lsBusy=0;
async function liveshow(on){if(!confirm(on?'Accendere LiveShow? Spegne: '+lsList:'Spegnere LiveShow e riaccendere quello che aveva spento?'))return;
lsBusy=1;load();try{await fetch('/liveshow',{method:'POST',body:JSON.stringify({on})})}finally{setTimeout(()=>{lsBusy=0;load()},3000)}}
let lsList='';
async function load(){const j=await (await fetch('/status')).json();t.textContent='Gaia agent · '+j.id;
const L=j.liveshow||{};lsList=[...(L.stop||[]),...(L.docker||[]).map(c=>c+' (docker)')].join(', ')||'niente';
ls.className=L.on?'on':'';lsT.textContent=L.on?'LIVE SHOW accesa':'LiveShow spenta';
lsB.textContent=lsBusy?'...':L.on?'spegni LiveShow':'accendi LiveShow';lsB.disabled=!!lsBusy;lsB.onclick=()=>liveshow(!L.on);
lsD.textContent=L.on?'dal '+(L.since||'?').replace('T',' ')+' · spenti: '+([...(L.stopped||[]),...(L.docker_stopped||[])].join(', ')||'niente'):'spegnerebbe: '+lsList;
b.textContent='MQTT '+j.mqtt+' · '+(j.connected?'collegato':'NON collegato')+' · watchdog '+(j.watchdog?'acceso':'spento');
s.innerHTML='<tr><th>servizio<th>stato<th>';
for(const x of j.services){if(!all.checked&&!x.enabled&&!x.running)continue;const r=s.insertRow();
const st=busy[x.name]?'<span class=dim>...</span>':x.running?'<span class=ok>acceso</span>':x.enabled?'<span class=no>giù</span>':'<span class=dim>spento</span>';
r.innerHTML='<td>'+x.name+'<td>'+st+'<td>';const c=r.cells[2];
for(const a of (x.enabled||x.running)?['restart','disable']:['enable']){const k=document.createElement('button');
k.textContent={restart:'riavvia',disable:'spegni',enable:'accendi'}[a];k.disabled=!!busy[x.name];k.onclick=()=>act(a,x.name);c.append(k,' ')}}}
all.onchange=load;load();setInterval(load,2000)</script>"""


def start(port, status_fn, command_fn, services_fn, log=print):
    """status_fn() -> dict con id/mqtt/connected/watchdog/services; command_fn(cmd) come un comando MQTT;
    services_fn() -> nomi ammessi. Ritorna il server (thread daemon) o None se la porta e' occupata."""

    class H(BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def _reply(self, code, obj, ctype="application/json; charset=utf-8"):
            data = obj.encode("utf-8") if isinstance(obj, str) else json.dumps(obj).encode("utf-8")
            self.send_response(code)
            self.send_header("content-type", ctype)
            self.send_header("cache-control", "no-store")
            self.send_header("content-length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            path = self.path.split("?")[0]
            if path == "/":
                return self._reply(200, PAGE, "text/html; charset=utf-8")
            if path == "/status":
                try:
                    return self._reply(200, {"ok": True, **status_fn()})
                except Exception as e:
                    return self._reply(500, {"ok": False, "error": str(e)})
            self._reply(404, {"ok": False, "error": "non trovato"})

        def do_POST(self):
            path = self.path.split("?")[0]
            if path not in ("/service", "/liveshow"):
                return self._reply(404, {"ok": False, "error": "non trovato"})
            origin = self.headers.get("Origin")
            if origin and not _ORIGIN_OK.match(origin):
                return self._reply(403, {"ok": False, "error": "origine non ammessa"})
            try:
                n = min(int(self.headers.get("content-length") or 0), 4096)
                j = json.loads(self.rfile.read(n) or b"{}")
            except Exception as e:
                return self._reply(400, {"ok": False, "error": str(e)})
            if path == "/liveshow":
                on = bool(j.get("on"))
                log(f"[Pagina] liveshow {on}")
                threading.Thread(target=command_fn, args=({"action": "liveshow", "value": on},), daemon=True).start()
                return self._reply(200, {"ok": True})
            try:
                action, name = j.get("action"), j.get("name")
                if action not in ("enable", "disable", "restart"):
                    raise ValueError("azione non valida")
                if name not in services_fn():
                    raise ValueError(f"servizio sconosciuto: {name}")
            except Exception as e:
                return self._reply(400, {"ok": False, "error": str(e)})
            log(f"[Pagina] {action} {name}")
            # come per MQTT: in un thread, start/stop possono metterci secondi
            threading.Thread(target=command_fn, args=({"action": action, "service": name},), daemon=True).start()
            self._reply(200, {"ok": True})

    class S(ThreadingHTTPServer):
        # su Windows SO_REUSEADDR lascia aprire due volte la stessa porta: niente, si rinuncia
        allow_reuse_address = False

    try:
        srv = S(("127.0.0.1", port), H)
    except OSError as e:
        log(f"[Pagina] porta {port} non disponibile ({e}): pagina dei servizi spenta")
        return None
    srv.daemon_threads = True
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    log(f"[Pagina] servizi su http://127.0.0.1:{port}/")
    return srv
