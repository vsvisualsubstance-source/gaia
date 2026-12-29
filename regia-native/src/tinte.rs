//! Palette nei casuali (29/12/2026, dalla Regia web v66): i colori che prende un Tessuto quando cambia a caso, dai
//! suoi pulsanti e dalla griglia VJ. Temi di quattro tinte comuni a tutti; ogni Tessuto dice quali dei suoi colori sono
//! fondo, ombra o luce (la sua palette casuale), il tema ci mette le tinte. Il bianco va solo sulle linee sottili.
//!
//! Il Tessuto semplice ("tessuto") nel motore non ha colori suoi da scegliere: qui non c'entra.

use crate::pagina::{hsl, r, rnd, Pagina};
use gaia_link::vj::PAL_LIB;
use serde_json::{json, Value};

pub type Tema = Vec<String>;

fn un<T: Copy>(a: &[T]) -> T { a[((rnd() * a.len() as f64) as usize).min(a.len() - 1)] }
fn rgb(c: &str) -> [f64; 3] { crate::mixer::hex_rgb(c).map(|x| x as f64 / 255.0) }
fn bianco(c: &str) -> bool { rgb(c).iter().all(|x| *x > 140.0 / 255.0) }
fn hsl_di(c: &str) -> (f64, f64, f64) {
    let [r, g, b] = rgb(c);
    let (a, z) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((a + z) / 2.0, a - z);
    if d <= 0.0 { return (0.0, 0.0, l); }
    let h = if a == r { ((g - b) / d).rem_euclid(6.0) } else if a == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

/// disegni di linee sottili: qui il bianco sta bene. `o` = i valori del Tessuto
pub fn sottile(key: &str, o: &Value) -> bool {
    let v = |k: &str| o[k].as_f64().unwrap_or(0.0);
    let n = |k: &str, l: &[i32]| l.contains(&(v(k) as i32));
    match key {
        "linee" | "rette" | "plexus" | "corde2" | "tavole" | "dati" => true,
        "wireframe" => v("corpo") < 0.5 && v("bit") < 0.5,
        "griglie" => v("fan") == 5.0 || v("riem") == 1.0,
        "processi" => n("fan", &[0, 2, 4, 5, 6]),
        "micelio" => n("vari", &[2, 4, 5, 6]),
        "spectra2" => v("grig") > 0.0 || n("vista", &[3, 5, 6, 9, 11, 12]),
        _ => false,
    }
}
/// il tema addosso al Tessuto; `g` = da che tinta partire (la palette B parte dalla seconda)
fn veste(tema: &[String], sottile: bool, base: Vec<String>, g: usize) -> Vec<String> {
    let senza: Vec<&String> = tema.iter().filter(|c| sottile || !bianco(c)).collect();
    let t = if senza.is_empty() { tema.iter().collect() } else { senza };
    let mut i = g;
    base.iter().map(|c| {
        let l = hsl_di(c).2;
        if l < 0.07 { return "#000000".to_string(); }
        let q = t[i % t.len()];
        i += 1;
        if bianco(q) { return q.clone(); }
        let (h, s, x) = hsl_di(q);
        hsl(h, s.max(0.7), (l * 0.55 + x * 0.45).clamp(0.09, 0.64))
    }).collect()
}
/// tinte vicine, complementari, triadi, una tinta sola con un accento
fn accordo() -> Tema {
    let (h, d) = (r(0.0, 360.0), un(&[-1.0, 1.0]));
    let l = un(&[[0.0, 28.0, -28.0, 180.0], [0.0, 180.0, 20.0, 200.0], [0.0, 120.0, 240.0, 30.0], [0.0, 150.0, 210.0, 30.0], [0.0, 14.0, -14.0, r(100.0, 260.0)], [0.0, r(40.0, 80.0), r(90.0, 140.0), r(170.0, 230.0)]]);
    l.iter().enumerate().map(|(i, x)| {
        let t = h + x * d + r(-7.0, 7.0);
        let z = t.rem_euclid(360.0);
        // i blu piu' chiari, perche' si vedano sul nero
        hsl(t, r(0.85, 1.0), if z > 215.0 && z < 285.0 { 0.56 } else { 0.5 } + r(-0.05, 0.05) - if i == 2 { 0.12 } else { 0.0 })
    }).collect()
}
fn tema(n: usize) -> Tema { PAL_LIB[n].1.map(String::from).to_vec() }
/// il tema comune a tutti i layer: quello scelto, se no uno a caso diverso da `prima`
pub fn comune(scelto: &str, prima: &str) -> (Tema, String) {
    if let Some(n) = PAL_LIB.iter().position(|p| p.0 == scelto) { return (tema(n), scelto.into()); }
    if rnd() < 0.6 {
        let l: Vec<usize> = (0..PAL_LIB.len()).filter(|n| PAL_LIB[*n].0 != prima).collect();
        let n = un(&l);
        (tema(n), PAL_LIB[n].0.into())
    } else { (accordo(), "accordo casuale".into()) }
}
/// i colori nuovi di un Tessuto ("col", ed eventualmente "colB"). `modo`: mix, pre, cas; `forza` = il tema comune;
/// `ult` = l'ultima palette pronta, che non si ripete subito
pub fn nuova(p: &Pagina, o: &Value, modo: &str, forza: Option<&Tema>, ult: &mut String) -> Value {
    let so = sottile(p.key, o);
    let vesti = |t: &[String]| json!({ "col": veste(t, so, (p.pal_random)(), 0), "colB": veste(t, so, (p.pal_random)(), 1) });
    if let Some(t) = forza { return vesti(t); }
    if modo == "pre" || modo != "cas" && rnd() < 0.6 {
        // le pronte: quelle comuni e quelle del Tessuto, senza le chiare dove il bianco sbianca
        let lib = PAL_LIB.iter().enumerate().filter(|(_, x)| so || !x.0.starts_with("Bianco") && x.0 != "Gesso").map(|(i, x)| (x.0, Err(i)));
        let sue = (p.palettes)().into_iter().filter(|x| so || !x.1.iter().any(|c| bianco(c))).map(|x| (x.0, Ok(x.1)));
        let mut l: Vec<(&str, Result<Vec<String>, usize>)> = lib.chain(sue).filter(|x| x.0 != ult.as_str()).collect();
        let (n, c) = l.swap_remove(((rnd() * l.len() as f64) as usize).min(l.len() - 1));
        *ult = n.into();
        return match c { Ok(c) => json!({ "col": c }), Err(i) => vesti(&tema(i)) };
    }
    let mut t = accordo();
    if so && rnd() < 0.25 { t[if rnd() < 0.6 { 0 } else { 3 }] = "#eef0fa".into(); }
    vesti(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_bianco_solo_sulle_linee() {
        let di = |k: &str| crate::pagina::PAGINE[crate::pagina::di(k).unwrap()];
        for p in crate::pagina::PAGINE {
            let o = json!({ "corpo": 1.0 });
            let mut u = String::new();
            for i in 0..300 {
                let prima = u.clone();
                let c = nuova(p, &o, ["mix", "pre", "cas"][i % 3], None, &mut u);
                assert!(i % 3 != 1 || u != prima, "{}: {u} due volte di fila", p.key);
                for (k, b) in [("col", true), ("colB", false)] {
                    let Some(v) = c[k].as_array() else { assert!(!b); continue };
                    assert_eq!(v.len(), p.cols.len(), "{}", p.key);
                    if !sottile(p.key, &o) { assert!(!v.iter().any(|x| bianco(x.as_str().unwrap())), "{} {u}: {v:?}", p.key); }
                }
            }
        }
        // il tema comune: lava rossa, linee con il bianco
        let t = tema(PAL_LIB.iter().position(|p| p.0 == "Bianco e rosso").unwrap());
        let (a, b) = (nuova(di("linee"), &json!({}), "mix", Some(&t), &mut String::new()), nuova(di("lava"), &json!({}), "no", Some(&t), &mut String::new()));
        assert_eq!(a["col"][0], json!("#f0f0f4"));
        let (h, s, _) = hsl_di(b["col"][0].as_str().unwrap());
        assert!((h < 20.0 || h > 340.0) && s > 0.6, "{b}");
        assert_eq!(comune("Neon", "").1, "Neon");
        assert!((0..200).all(|_| comune("", "RGB").1 != "RGB"));
        assert_eq!(hsl_di("#ff8000").2, 0.5);
    }
}
