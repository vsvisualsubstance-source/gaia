//! FX audio della clip (11/12/2026): una clip della timeline o un cue della scaletta puo' avere la
//! sua reattivita' audio, nel campo "aud" come quella del canale (`{scale: {b: "low", a: 0.4}, ...}`).
//! Finche' e' in onda il motore usa quella al posto del canale (Chan::clip_aud). Tre modi:
//! 0 = come il canale (niente "ar", niente "aud"), 1 = sua ("aud"), 2 = no ("ar": false; "aud" resta
//! da parte e torna se si riaccende). La v8 ignora "aud": li' la clip segue il canale.

use crate::mixer::{ABANDS, ATGT};
use crate::AudRow;
use serde_json::{Value, json};
use slint::{Model, ModelRc, VecModel};
use std::rc::Rc;

thread_local! {
    /// un modello solo per pannello (0 timeline, 1 scaletta): se si rifacesse a ogni aggiornamento
    /// le tendine delle bande si chiuderebbero appena aperte
    static MODELS: [Rc<VecModel<AudRow>>; 2] = [Rc::new(VecModel::default()), Rc::new(VecModel::default())];
}

/// righe della clip nel modello del pannello `which`, toccando solo quelle cambiate
pub fn model(which: usize, v: &Value) -> ModelRc<AudRow> {
    MODELS.with(|m| {
        let m = &m[which.min(1)];
        for (k, r) in rows(v).into_iter().enumerate() {
            if k < m.row_count() {
                if m.row_data(k).as_ref() != Some(&r) {
                    m.set_row_data(k, r);
                }
            } else {
                m.push(r);
            }
        }
        ModelRc::from(m.clone())
    })
}

/// modo della clip: 0 canale, 1 sua, 2 spenta
pub fn mode(v: &Value) -> i32 {
    if v["ar"].as_bool() == Some(false) {
        2
    } else if v["aud"].is_object() {
        1
    } else {
        0
    }
}

/// reattivita' del canale `ch` com'e' adesso nel banco, nel formato del campo "aud"
fn of_channel(ch: Option<usize>) -> Value {
    let aud = ch.and_then(|i| crate::mixer_ui::with(|m| m.chans.get(i).map(|c| c.aud)));
    let mut o = serde_json::Map::new();
    for (k, t) in ATGT.iter().enumerate() {
        let (b, a) = aud.map(|x| x[k]).unwrap_or((0, 0.5));
        o.insert(t.0.into(), json!({ "b": ABANDS.get(b).map(|z| z.0).unwrap_or("off"), "a": a }));
    }
    Value::Object(o)
}

/// cambia modo; passando a "sua" la prima volta parte dalla reattivita' del canale `ch`
pub fn set_mode(v: &mut Value, m: i32, ch: Option<usize>) {
    let Some(o) = v.as_object_mut() else { return };
    match m {
        1 => {
            o.remove("ar");
            if !o.get("aud").is_some_and(|a| a.is_object()) {
                o.insert("aud".into(), of_channel(ch));
            }
        }
        2 => {
            o.insert("ar".into(), json!(false));
        }
        _ => {
            o.remove("ar");
            o.remove("aud");
        }
    }
}

/// righe per il pannello (banda e quanto per ogni effetto)
pub fn rows(v: &Value) -> Vec<AudRow> {
    ATGT.iter()
        .map(|t| {
            let x = &v["aud"][t.0];
            let b = x["b"].as_str().and_then(|b| ABANDS.iter().position(|z| z.0 == b)).unwrap_or(0);
            AudRow { label: t.1.into(), band: b as i32, amount: x["a"].as_f64().unwrap_or(0.5) as f32 }
        })
        .collect()
}

/// banda (`band`) o quanto (`amount`) dell'effetto k
pub fn set(v: &mut Value, k: usize, band: Option<usize>, amount: Option<f64>) -> bool {
    let Some(t) = ATGT.get(k) else { return false };
    if !v["aud"].is_object() {
        return false;
    }
    if !v["aud"][t.0].is_object() {
        v["aud"][t.0] = json!({ "b": "off", "a": 0.5 });
    }
    if let Some(b) = band.and_then(|b| ABANDS.get(b)) {
        v["aud"][t.0]["b"] = json!(b.0);
    }
    if let Some(a) = amount {
        v["aud"][t.0]["a"] = json!((a.clamp(0.0, 1.0) * 1000.0).round() / 1000.0);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modi_della_clip() {
        let mut q = json!({ "src": "plasma" });
        assert_eq!(mode(&q), 0);
        set_mode(&mut q, 1, None);
        assert_eq!(mode(&q), 1);
        assert_eq!(q["aud"]["scale"]["b"], "off");
        assert!(set(&mut q, 1, Some(5), Some(0.8)));
        assert_eq!(q["aud"]["noise"], json!({ "b": "beat", "a": 0.8 }));
        set_mode(&mut q, 2, None);
        assert_eq!(mode(&q), 2);
        set_mode(&mut q, 1, None);
        assert_eq!(q["aud"]["noise"]["b"], "beat", "riaccesa ritrova i suoi FX audio");
        set_mode(&mut q, 0, None);
        assert!(q.get("aud").is_none() && q.get("ar").is_none());
        let r = rows(&json!({ "aud": { "color": { "b": "high", "a": 0.3 } } }));
        assert_eq!((r[3].band, r[0].band), (3, 0));
    }
}
