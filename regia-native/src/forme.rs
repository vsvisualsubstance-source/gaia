//! Slice e maschere di un'uscita (28/12/2026, come la Regia v56 e l'Advanced Output di Resolume):
//! dati nel formato del set (`sl`, `mk`), operazioni sui vertici e sui gruppi, import da Resolume.

use crate::mapping::{Map, apply_h, homog, inv3};
use gaia_link::maschere::{Maschera, Nodo, P};
use serde_json::{Value, json};

/// una parte della sorgente su una zona dell'uscita (percentuali come nella Regia web)
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub fl: f64,
    pub fr: f64,
    pub ft: f64,
    pub fb: f64,
    pub map: Map,
}

impl Slice {
    pub fn new(id: String, name: &str) -> Self {
        Slice { id, name: name.into(), on: true, x: 0.0, y: 0.0, w: 100.0, h: 100.0, fl: 0.0, fr: 0.0, ft: 0.0, fb: 0.0, map: Map::default() }
    }

    pub fn from_json(v: &Value, k: usize) -> Self {
        let f = |k: &str, d: f64| v[k].as_f64().unwrap_or(d);
        Slice {
            id: v["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("s{k}")),
            name: v["name"].as_str().unwrap_or("Slice").into(),
            on: v["on"].as_bool().unwrap_or(true),
            x: f("x", 0.0),
            y: f("y", 0.0),
            w: f("w", 100.0),
            h: f("h", 100.0),
            fl: f("fl", 0.0),
            fr: f("fr", 0.0),
            ft: f("ft", 0.0),
            fb: f("fb", 0.0),
            map: Map::from_json(&v["map"]),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "on": self.on, "x": r3(self.x), "y": r3(self.y), "w": r3(self.w), "h": r3(self.h),
                "fl": r3(self.fl), "fr": r3(self.fr), "ft": r3(self.ft), "fb": r3(self.fb), "map": self.map.to_json() })
    }

    /// contorno sull'uscita (slPoly)
    pub fn contorno(&self) -> Vec<P> {
        let h = homog(&self.map.corners);
        (0..4)
            .flat_map(|e| (0..16).map(move |s| (e, s as f64 / 16.0)))
            .map(|(e, t)| {
                let (u, v) = [(t, 0.0), (1.0, t), (1.0 - t, 1.0), (0.0, 1.0 - t)][e];
                self.map.warp(&h, u, v)
            })
            .collect()
    }
}

pub fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

pub fn dentro(p: &[P], x: f64, y: f64) -> bool {
    let mut c = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + p.len() - 1) % p.len()]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
    }
    c
}

/// cosa fa un tasto sul vertice `j`; torna il vertice da scegliere dopo, None = non si puo'
pub fn vertice(n: &mut Vec<Nodo>, j: usize, op: &str) -> Option<usize> {
    let len = n.len();
    let j = j % len;
    let mid = |a: P, b: P| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    match op {
        // a meta' del tratto dopo, la curva resta uguale (de Casteljau)
        "add" => {
            let (a, b) = (n[j], n[(j + 1) % len]);
            let (q0, q1, q2) = (mid(a.p, a.o), mid(a.o, b.i), mid(b.i, b.p));
            let (r0, r1) = (mid(q0, q1), mid(q1, q2));
            n[j].o = q0;
            n[(j + 1) % len].i = q2;
            n.insert(j + 1, Nodo { p: mid(r0, r1), i: r0, o: r1 });
            return Some(j + 1);
        }
        "del" => {
            if len <= 3 {
                return None;
            }
            n.remove(j);
            return Some(j % n.len());
        }
        "corner" => n[j] = Nodo::angolo(n[j].p),
        "all" => n.iter_mut().for_each(|x| *x = Nodo::angolo(x.p)),
        "smooth" => {
            let (p, q, c) = (n[(j + len - 1) % len].p, n[(j + 1) % len].p, n[j].p);
            let d = [(q[0] - p[0]) / 6.0, (q[1] - p[1]) / 6.0];
            n[j].i = [c[0] - d[0], c[1] - d[1]];
            n[j].o = [c[0] + d[0], c[1] + d[1]];
        }
        _ => {}
    }
    Some(j)
}

/// riquadro di piu' maschere, maniglie comprese: x0, y0, x1, y1
pub fn riquadro<'a>(m: impl Iterator<Item = &'a Maschera>) -> [f64; 4] {
    m.flat_map(|m| &m.nodi).flat_map(|n| [n.p, n.i, n.o]).fold([1e9, 1e9, -1e9, -1e9], |b, q| [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])])
}

/// maniglie del gruppo: quattro angoli (scala) e il tondo sopra (ruota)
pub fn maniglie(b: [f64; 4]) -> [P; 5] {
    [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]], [(b[0] + b[2]) / 2.0, b[1] - 0.06]]
}

/// specchia una forma: i vertici si leggono al contrario, le maniglie si scambiano
pub fn specchia(n: &mut [Nodo], f: impl Fn(P) -> P) {
    for x in n.iter_mut() {
        *x = Nodo { p: f(x.p), i: f(x.o), o: f(x.i) };
    }
    n.reverse();
}

// ---------- import dell'Advanced Output di Resolume ----------

/// uno screen di Resolume: slice (la prima accesa fa da principale) e maschere
#[derive(Debug, Default)]
pub struct Schermo {
    pub name: String,
    pub slice: Vec<Slice>,
    pub mk: Vec<Maschera>,
}

type El<'a, 'i> = roxmltree::Node<'a, 'i>;

fn figli<'a, 'i: 'a>(e: Option<El<'a, 'i>>, tag: &'static str) -> impl Iterator<Item = El<'a, 'i>> {
    e.into_iter().flat_map(|e| e.children()).filter(move |c| c.is_element() && c.tag_name().name() == tag)
}

fn figlio<'a, 'i: 'a>(e: Option<El<'a, 'i>>, tag: &'static str) -> Option<El<'a, 'i>> {
    figli(e, tag).next()
}

fn param<'a>(e: El<'a, '_>, gruppo: &str, nome: &str) -> Option<&'a str> {
    let g = figli(Some(e), "Params").find(|p| p.attribute("name") == Some(gruppo))?;
    g.children().find(|c| c.attribute("name") == Some(nome))?.attribute("value")
}

fn num(e: El, a: &str) -> Option<f64> {
    e.attribute(a)?.trim().parse::<f64>().ok().filter(|x| x.is_finite())
}

fn punti(e: Option<El>) -> Vec<P> {
    figli(e, "v").map(|v| [num(v, "x").unwrap_or(0.0), num(v, "y").unwrap_or(0.0)]).collect()
}

/// il file .xml dell'Advanced Output -> screen (resImport)
pub fn resolume(txt: &str) -> Result<Vec<Schermo>, String> {
    let doc = roxmltree::Document::parse(txt.trim_start_matches('\u{feff}')).map_err(|e| format!("il file non è un XML valido ({e})"))?;
    let cs = doc.descendants().find(|n| n.tag_name().name() == "CurrentCompositionTextureSize");
    let mis = |e: Option<El>, a: &str, d: f64| e.and_then(|e| num(e, a)).filter(|x| *x > 0.0).unwrap_or(d);
    let (cw, ch) = (mis(cs, "width", 1920.0), mis(cs, "height", 1080.0));
    let setup = doc.descendants().find(|n| n.tag_name().name() == "ScreenSetup");
    let mut out = Vec::new();
    for (si, sc) in figli(figlio(setup, "screens"), "Screen").enumerate() {
        let dev = figlio(Some(sc), "OutputDevice").and_then(|d| d.children().find(|c| c.attribute("width").is_some()));
        let (ow, oh) = (mis(dev, "width", cw), mis(dev, "height", ch));
        let mut s = Schermo { name: param(sc, "Params", "Name").map(str::to_string).unwrap_or(format!("Screen {}", si + 1)), ..Default::default() };
        for ly in figlio(Some(sc), "layers").into_iter().flat_map(|l| l.children()).filter(|c| c.is_element()) {
            let tag = ly.tag_name().name();
            let name = param(ly, "Common", "Name").unwrap_or(tag);
            let on = param(ly, "Common", "Enabled") != Some("0");
            if tag == "Slice" {
                if let Some(x) = slice_resolume(ly, name, on, (cw, ch), (ow, oh)) {
                    s.slice.push(x);
                }
            } else if tag == "Mask" {
                let inv = param(ly, "Output", "Invert") == Some("1");
                let forma = figlio(figlio(Some(ly), "ShapeObject"), "Shape");
                let quanti = figli(forma, "Contour").count();
                for ct in figli(forma, "Contour") {
                    let p: Vec<P> = punti(figlio(Some(ct), "points")).iter().map(|p| [p[0] / ow, p[1] / oh]).collect();
                    let nodi = contorno_resolume(&p, figlio(Some(ct), "segments").and_then(|s| s.text()).unwrap_or("").trim());
                    if nodi.len() >= 2 {
                        let name = if quanti > 1 { format!("{name} · {}", s.mk.len() + 1) } else { name.to_string() };
                        s.mk.push(Maschera { id: String::new(), name, on, inv, fe: 0.0, nodi });
                    }
                }
            }
        }
        out.push(s);
    }
    if out.is_empty() {
        return Err("nel file non c'è nessuno screen (serve l'Advanced Output di Resolume)".into());
    }
    Ok(out)
}

fn slice_resolume(ly: El, name: &str, on: bool, (cw, ch): (f64, f64), (ow, oh): (f64, f64)) -> Option<Slice> {
    let ir = punti(figlio(Some(ly), "InputRect"));
    if ir.len() < 4 {
        return None;
    }
    let lim = |q: usize| ir.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[q]), a.1.max(p[q])));
    let ((x0, x1), (y0, y1)) = (lim(0), lim(1));
    let wp = figlio(Some(ly), "Warper");
    let bw = figlio(wp, "BezierWarper");
    let n = |a: &str| bw.and_then(|b| num(b, a)).unwrap_or(0.0).clamp(0.0, 100.0) as usize;
    let (mut gw, mut gh) = (n("controlWidth"), n("controlHeight"));
    let mut g = punti(figlio(bw, "vertices"));
    if gw < 2 || gh < 2 || g.len() != gw * gh {
        let r = punti(figlio(Some(ly), "OutputRect"));
        if r.len() < 4 {
            return None;
        }
        g = vec![r[0], r[1], r[3], r[2]];
        (gw, gh) = (2, 2);
    }
    let hm = figlio(wp, "Homography");
    if let (Ok(a), Ok(b)) = (<[P; 4]>::try_from(punti(figlio(hm, "src"))), <[P; 4]>::try_from(punti(figlio(hm, "dst")))) {
        if a.iter().zip(&b).any(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]) > 0.01) {
            let m = mul3(&homog(&b), &inv3(&homog(&a)));
            g.iter_mut().for_each(|p| *p = apply_h(&m, p[0], p[1]));
        }
    }
    g.iter_mut().for_each(|p| *p = [p[0] / ow, p[1] / oh]);
    let mut s = Slice::new(String::new(), name);
    s.on = on;
    (s.x, s.y) = (x0 / cw * 100.0, y0 / ch * 100.0);
    (s.w, s.h) = (((x1 - x0) / cw * 100.0).max(0.1), ((y1 - y0) / ch * 100.0).max(0.1));
    s.map = da_griglia(&g, gw, gh);
    Some(s)
}

fn mul3(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    std::array::from_fn(|k| (0..3).map(|q| a[k / 3 * 3 + q] * b[q * 3 + k % 3]).sum())
}

/// contorno di Resolume (punti e segmenti: C = curva, L = dritto) -> vertici con maniglie (resNodes)
fn contorno_resolume(p: &[P], seg: &str) -> Vec<Nodo> {
    let Some(p0) = p.first() else { return Vec::new() };
    let mut n = vec![Nodo::angolo(*p0)];
    let tutte = "C".repeat(p.len() / 3);
    let mut k = 0;
    for c in if seg.is_empty() { &tutte } else { seg }.chars() {
        if c == 'C' {
            let (Some(&c1), Some(&c2)) = (p.get(k + 1), p.get(k + 2)) else { break };
            n.last_mut().unwrap().o = c1;
            let Some(&nx) = p.get(k + 3) else {
                n[0].i = c2;
                break;
            };
            n.push(Nodo { p: nx, i: c2, o: nx });
            k += 3;
        } else {
            let Some(&nx) = p.get(k + 1) else { break };
            n.push(Nodo::angolo(nx));
            k += 1;
        }
    }
    n
}

/// griglia di punti (cw x ch) -> mapping: corner pin se e' una prospettiva pura, altrimenti mesh (gridToMap)
fn da_griglia(g: &[P], cw: usize, ch: usize) -> Map {
    let c = [g[0], g[cw - 1], g[cw * ch - 1], g[(ch - 1) * cw]];
    let h = homog(&c);
    let u = |i: usize, n: usize| i as f64 / (n - 1) as f64;
    let mut m = Map { corners: c, ..Default::default() };
    let dev = (0..cw * ch).map(|k| { let (q, p) = (apply_h(&h, u(k % cw, cw), u(k / cw, ch)), g[k]); (q[0] - p[0]).hypot(q[1] - p[1]) }).fold(0.0, f64::max);
    if dev < 0.0008 {
        return m;
    }
    let n = if cw == ch && cw <= 8 { cw } else { cw.max(ch).clamp(3, 8) };
    let hi = inv3(&h);
    let bil = |uu: f64, v: f64| -> P {
        let (fx, fy) = (uu * (cw - 1) as f64, v * (ch - 1) as f64);
        let (i, j) = ((fx as usize).min(cw - 2), (fy as usize).min(ch - 2));
        let (tx, ty) = (fx - i as f64, fy - j as f64);
        let (a, b, c, d) = (g[j * cw + i], g[j * cw + i + 1], g[(j + 1) * cw + i], g[(j + 1) * cw + i + 1]);
        [0, 1].map(|q| (a[q] * (1.0 - tx) + b[q] * tx) * (1.0 - ty) + (c[q] * (1.0 - tx) + d[q] * tx) * ty)
    };
    m.mesh = true;
    m.n = n;
    m.off = (0..n * n)
        .map(|k| {
            let (a, b) = (u(k % n, n), u(k / n, n));
            let p = bil(a, b);
            let [s, t] = apply_h(&hi, p[0], p[1]);
            [s - a, t - b]
        })
        .collect();
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use gaia_link::maschere::{ovale, rettangolo};

    #[test]
    fn vertici() {
        let mut n = ovale(0.5, 0.5, 0.2, 0.2);
        let area = |n: &[Nodo]| {
            let c = Maschera { id: String::new(), name: String::new(), on: true, inv: true, fe: 0.0, nodi: n.to_vec() }.contorno(64);
            (0..c.len()).map(|k| c[k][0] * c[(k + 1) % c.len()][1] - c[(k + 1) % c.len()][0] * c[k][1]).sum::<f64>() / 2.0
        };
        let a = area(&n);
        // il vertice in piu' (anche dopo l'ultimo) non cambia la forma
        assert_eq!((vertice(&mut n, 1, "add"), vertice(&mut n, 4, "add"), n.len()), (Some(2), Some(5), 6));
        assert!((area(&n) - a).abs() < 1e-4);
        specchia(&mut n, |q| [1.0 - q[0], q[1]]);
        assert!((area(&n) - a).abs() < 1e-4, "specchiata: stesso verso");
        let mut r = rettangolo(0.3, 0.3, 0.7, 0.7);
        assert_eq!((vertice(&mut r, 3, "del"), vertice(&mut r, 0, "del")), (Some(0), None));
        vertice(&mut n, 0, "all");
        assert!(n.iter().all(|x| x.i == x.p && x.o == x.p));
    }

    #[test]
    fn da_resolume() {
        let v = |p: &[[f64; 2]]| p.iter().map(|p| format!("<v x=\"{}\" y=\"{}\"/>", p[0], p[1])).collect::<String>();
        let q = [[0.0, 0.0], [960.0, 0.0], [960.0, 1080.0], [0.0, 1080.0]];
        let com = |n: &str, on: u8| format!("<Params name=\"Common\"><Param name=\"Name\" value=\"{n}\"/><Param name=\"Enabled\" value=\"{on}\"/></Params>");
        let xml = format!(
            "<?xml version=\"1.0\"?><XmlState><ScreenSetup><CurrentCompositionTextureSize width=\"1920\" height=\"1080\"/><screens>
             <Screen><Params name=\"Params\"><Param name=\"Name\" value=\"Palco\"/></Params><OutputDevice><OutputDeviceVirtual width=\"1280\" height=\"720\"/></OutputDevice><layers>
               <Slice>{}<InputRect>{}</InputRect><OutputRect>{}</OutputRect></Slice>
               <Slice>{}<InputRect>{}</InputRect><Warper><BezierWarper controlWidth=\"3\" controlHeight=\"2\"><vertices>{}</vertices></BezierWarper></Warper></Slice>
               <Mask>{}<Params name=\"Output\"><Param name=\"Invert\" value=\"1\"/></Params><ShapeObject><Shape><Contour><points>{}</points><segments>LLL</segments></Contour></Shape></ShapeObject></Mask>
             </layers></Screen><Screen/></screens></ScreenSetup></XmlState>",
            com("Muro", 1), v(&q), v(&[[640.0, 0.0], [1280.0, 0.0], [1280.0, 720.0], [640.0, 720.0]]),
            com("Curva", 0), v(&q), v(&[[0.0, 0.0], [640.0, 72.0], [1280.0, 0.0], [0.0, 720.0], [640.0, 720.0], [1280.0, 720.0]]),
            com("Tondo", 1), v(&[[128.0, 72.0], [640.0, 72.0], [640.0, 360.0], [128.0, 360.0]])
        );
        let s = resolume(&xml).unwrap();
        assert_eq!((s.len(), s[0].name.as_str(), s[1].name.as_str(), s[0].slice.len(), s[0].mk.len()), (2, "Palco", "Screen 2", 2, 1));
        let (a, b, m) = (&s[0].slice[0], &s[0].slice[1], &s[0].mk[0]);
        assert_eq!((a.name.as_str(), a.on, a.w, a.map.mesh, a.map.corners[0], a.map.corners[2]), ("Muro", true, 50.0, false, [0.5, 0.0], [1.0, 1.0]));
        // la curva diventa una mesh 3x3 che passa dal punto abbassato
        assert!(!b.on && b.map.mesh && b.map.n == 3);
        let p = b.map.handles()[1];
        assert!((p[0] - 0.5).abs() < 1e-6 && (p[1] - 0.1).abs() < 1e-6, "{p:?}");
        assert!(m.inv && m.nodi.len() == 4 && m.dentro(0.3, 0.3) && !m.dentro(0.7, 0.3));
        assert!(resolume("<a/>").is_err() && resolume("ciao").is_err());
    }

    #[test]
    fn slice_json() {
        let mut s = Slice::new("1.s1".into(), "Slice 2");
        s.map.mesh = true;
        s.map.corners[1] = [0.5, 0.1];
        s.fl = 3.5;
        assert_eq!(Slice::from_json(&s.to_json(), 0), s);
        assert!(dentro(&s.contorno(), 0.2, 0.5) && !dentro(&s.contorno(), 0.95, 0.05));
    }
}
