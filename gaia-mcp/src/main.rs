//! gaia-mcp: server MCP di Gaia (14/12/2026, docs/da-fare-show.md voce 3).
//!
//! Un agente (Claude Code, Codex, un modello locale in un harness MCP) legge lo stato della
//! piattaforma show: bridge della Plancia, progetti, montaggio della Regia, motori audio e video,
//! orologio, servizi dell'agente. Fase 1: SOLA LETTURA. Legge i file del bridge (plancia/data),
//! fa solo GET al bridge, apre connessioni ai motori che ascoltano e basta, si iscrive allo stato
//! MQTT dell'agente. Non scrive niente e non manda comandi.
//!
//! Protocollo: JSON-RPC 2.0 su stdin/stdout, un messaggio per riga (trasporto stdio di MCP).
//! Configurazione con variabili d'ambiente: GAIA_ROOT (cartella del repo), GAIA_BRIDGE
//! (127.0.0.1:8080), GAIA_AUDIO_WS (ws://127.0.0.1:8790), GAIA_VIDEO_WS (ws://127.0.0.1:8791),
//! GAIA_MQTT (127.0.0.1:11883).

mod tools;

use serde_json::{Value, json};
use std::io::{BufRead, Write};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROTOCOL: &str = "2025-06-18";

const INSTRUCTIONS: &str = "Server MCP di Gaia (piattaforma show: Plancia, motori audio/video, Regia, Show). \
Fase 1, sola lettura: nessun tool cambia lo show. Parti da gaia_status, poi gaia_project action=list. \
La mappa del sistema e' in gaia_docs name=schema-comunicazione. Regole: non chiedere mai di accendere \
uscite sul proiettore; se uno show e' caricato o la modalita' show e' accesa, si e' in scena: solo lettura.";

fn main() {
    let ctx = tools::Ctx::from_env();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let v: Vec<Value> = batch.iter().filter_map(|m| handle(&ctx, m)).collect();
                (!v.is_empty()).then(|| Value::Array(v))
            }
            Ok(m) => handle(&ctx, &m),
            Err(e) => Some(err(Value::Null, -32700, &format!("JSON non valido: {e}"))),
        };
        if let Some(r) = reply {
            if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

fn err(id: Value, code: i64, msg: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
}

/// un messaggio JSON-RPC -> la risposta (None per le notifiche)
fn handle(ctx: &tools::Ctx, m: &Value) -> Option<Value> {
    let id = m.get("id").cloned();
    let method = m["method"].as_str().unwrap_or("");
    let id = id?; // notifiche (notifications/initialized, cancelled...): nessuna risposta
    let ok = |result: Value| Some(json!({ "jsonrpc": "2.0", "id": id.clone(), "result": result }));
    match method {
        "initialize" => {
            let asked = m["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL);
            ok(json!({
                "protocolVersion": asked,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "gaia-mcp", "version": VERSION },
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({ "tools": tools::list() })),
        "tools/call" => {
            let name = m["params"]["name"].as_str().unwrap_or("");
            let args = m["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
            // un errore di un tool non deve far cadere il server a meta' sessione dell'agente
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tools::call(ctx, name, &args)));
            let (text, is_err) = match r {
                Ok(Ok(v)) => (tools::render(&v), false),
                Ok(Err(e)) => (e, true),
                Err(_) => (format!("errore interno di gaia-mcp nel tool {name}"), true),
            };
            ok(json!({ "content": [{ "type": "text", "text": text }], "isError": is_err }))
        }
        "resources/list" => ok(json!({ "resources": [] })),
        "prompts/list" => ok(json!({ "prompts": [] })),
        _ => Some(err(id, -32601, &format!("metodo sconosciuto: {method}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocollo() {
        let ctx = tools::Ctx::test(std::env::temp_dir());
        let r = handle(&ctx, &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}})).unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], "gaia-mcp");
        assert!(handle(&ctx, &json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let l = handle(&ctx, &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        let names: Vec<&str> = l["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["gaia_status", "gaia_project", "gaia_regia", "gaia_engine", "gaia_docs"]);
        let e = handle(&ctx, &json!({"jsonrpc":"2.0","id":3,"method":"boh"})).unwrap();
        assert_eq!(e["error"]["code"], -32601);
        let c = handle(&ctx, &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nessuno","arguments":{}}})).unwrap();
        assert_eq!(c["result"]["isError"], true);
    }
}
