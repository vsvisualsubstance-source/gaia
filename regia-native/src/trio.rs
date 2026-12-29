//! Pezzi comuni alle pagine dei tre Tessuti arrivati con la Regia web v66: Griglie, Processi, Dati (nel motore
//! hanno in comune video-engine/src/trio.rs).

use crate::linee::q;
use crate::pagina::{hsl, r, Par};
use serde_json::{json, Map, Value};

pub fn metti(o: &mut Map<String, Value>, v: &[(&str, f64)]) {
    for (k, x) in v { o.insert(k.to_string(), json!(x)); }
}
/// valori nei limiti della tabella, interi dove servono; il motore riparte col disegno nuovo
pub fn fine(par: &[Par], scelte: fn(&str) -> &'static [&'static str], mut o: Map<String, Value>) -> Value {
    for f in par {
        if let Some(x) = o.get(f.0).and_then(Value::as_f64) {
            let x = x.clamp(f.2, f.3);
            o.insert(f.0.into(), json!(if f.5 == "n" || !scelte(f.5).is_empty() { x.round() } else { (x * 1000.0).round() / 1000.0 }));
        }
    }
    o.insert("restart".into(), json!(true));
    Value::Object(o)
}
/// palette nuova a caso (palCaso delle tre pagine): fondo nero e tre tinte lontane
pub fn pal_random() -> Vec<String> {
    let h = r(0.0, 360.0);
    let v = if q(0.3) { r(20.0, 45.0) } else { r(95.0, 170.0) };
    vec!["#000000".into(), hsl(h, 1.0, r(0.45, 0.56)), hsl(h + v, 1.0, r(0.42, 0.58)), hsl(h - v * r(0.6, 1.0), r(0.75, 1.0), r(0.22, 0.45)), hsl(h + v * 0.5 + if q(0.5) { 180.0 } else { 0.0 }, 1.0, 0.55)]
}

#[cfg(test)]
pub fn prova(p: &crate::pagina::Pagina, fantasie: usize, preset: usize, forma: fn(&Value) -> Value, tutto: fn(&Value) -> Value) {
    assert_eq!(((p.builtin)().len(), (p.palettes)().len(), (p.pal_random)().len()), (preset, 14, 5));
    let nei_limiti = |n: &str, v: &Value| {
        for (k, x) in v.as_object().unwrap() {
            if k.starts_with("col") || k == "restart" { continue; }
            let f = p.par.iter().find(|f| f.0 == k).unwrap_or_else(|| panic!("{n}: {k}"));
            assert!((f.2..=f.3).contains(&x.as_f64().unwrap()), "{n}: {k} {x}");
        }
    };
    for (n, v) in (p.builtin)() { nei_limiti(n, &v); }
    let mut viste = std::collections::BTreeSet::new();
    for i in 0..1500 {
        let fan = (i % fantasie) as f64;
        let a = forma(&json!({ "fan": fan }));
        assert!(a["fan"] == json!(fan) && a.get("col").is_none() && a["restart"] == json!(true));
        let b = tutto(&json!({}));
        assert!(b["col"].as_array().unwrap().len() == 5 && b["cx"] == json!(0.0));
        assert!(p.fissi.iter().all(|k| a.get(*k).is_none() && b.get(*k).is_none()));
        nei_limiti("stessa", &a);
        nei_limiti("tutto", &b);
        viste.insert(b["fan"].as_f64().unwrap() as usize);
    }
    assert_eq!(viste.len(), fantasie);
}
