//! Finale comune a Tessuto Fluido e Plexus (28/12/2026): le due pagine finiscono uguali. Scia, bagliore, separazione
//! RGB, limite del bianco sulla luminosita' media, contrasto, vignetta e grana. L'inversione e il giro di tinta
//! si fanno sui colori della palette, non sull'immagine.

use crate::catena::{F16, OUTF};
use crate::pagina::{self, mk, Ctx, Kit, Tx};

/// media del quadro: 8x8 caselle da 64 letture, poi una
const SH_MED: &str = r#"
struct U { lato: f32 };
@fragment fn fs_med(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    for (var y = 0; y < 8; y++) { for (var x = 0; x < 8; x++) { c += tx(A, smp, i.uv + (vec2<f32>(f32(x), f32(y)) - 3.5) / 8.0 / u.lato).rgb; } }
    return vec4<f32>(c / 64.0, 1.0);
}
"#;
const SH_SCIA: &str = r#"
struct U { k: f32 };
@fragment fn fs_scia(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(max(tx(A, smp, i.uv).rgb, tx(B, smp, i.uv).rgb * u.k), 1.0); }
"#;
const SH_GIU: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_giu4(i: VOut) -> @location(0) vec4<f32> {
    let d = vec2<f32>(u.dx, u.dy);
    let e = vec2<f32>(u.dx, -u.dy);
    return vec4<f32>((tx(A, smp, i.uv + d).rgb + tx(A, smp, i.uv - d).rgb + tx(A, smp, i.uv + e).rgb + tx(A, smp, i.uv - e).rgb) * 0.25, 1.0);
}
"#;
const SH_SFO: &str = r#"
struct U { dx: f32, dy: f32 };
@fragment fn fs_sfo(i: VOut) -> @location(0) vec4<f32> {
    let d = vec2<f32>(u.dx, u.dy);
    var c = tx(A, smp, i.uv).rgb * 0.227;
    c += (tx(A, smp, i.uv + d * 1.38).rgb + tx(A, smp, i.uv - d * 1.38).rgb) * 0.316 + (tx(A, smp, i.uv + d * 3.23).rgb + tx(A, smp, i.uv - d * 3.23).rgb) * 0.0703;
    return vec4<f32>(c, 1.0);
}
"#;
/// A quadro, B bagliore, D media (1 pixel)
const SH_FIN: &str = r#"
struct U { bag: f32, sep: f32, cont: f32, grana: f32, vign: f32, lim: f32, sem: f32, k: f32, jx: f32, jy: f32, rx: f32, ry: f32 };
@fragment fn fs_fin(i: VOut) -> @location(0) vec4<f32> {
    let p = (i.uv - 0.5) / u.k + 0.5 + vec2<f32>(u.jx, u.jy);
    let d = vec2<f32>(u.sep, -u.sep * 0.25) / vec2<f32>(u.rx, u.ry);
    var c = vec3<f32>(tx(A, smp, p - d).r, tx(A, smp, p).g, tx(A, smp, p + d).b) + tx(B, smp, p).rgb * u.bag;
    c *= min(1.0, u.lim / max(dot(textureLoad(D, vec2<i32>(0), 0).rgb, vec3<f32>(0.3, 0.59, 0.11)), 1e-3));
    c = clamp((c - 0.5) * u.cont + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    let e = (i.uv - 0.5) * 2.0;
    c *= 1.0 - u.vign * ss(0.35, 1.9, dot(e, e));
    c += (h2(i.pos.xy + u.sem * 917.0) - 0.5) * u.grana * (0.25 + 0.75 * max(c.r, max(c.g, c.b)));
    return vec4<f32>(c, 1.0);
}
"#;

/// i cinque passaggi, nell'ordine; nel Kit di chi li usa stanno in fila da `base`
pub fn passi() -> [pagina::Passo; 5] {
    let p = pagina::passo;
    [p("fs_med", &[SH_MED], 1, F16), p("fs_scia", &[SH_SCIA], 2, F16), p("fs_giu4", &[SH_GIU], 1, F16), p("fs_sfo", &[SH_SFO], 1, F16), p("fs_fin", &[SH_FIN], 3, OUTF)]
}

/// valori di un fotogramma, con la spinta dell'audio
pub struct Fine { pub passo: f64, pub scia: f64, pub bag: f64, pub sep: f64, pub cont: f64, pub grana: f64, pub vign: f64, pub lim: f64, pub zoom: f64, pub scossa: f64, pub caso: [f32; 3] }

/// texture grandi quanto il quadro: la scena si disegna in `sc`, il risultato sta in `out`
pub struct Coda { pub dis: (u32, u32), pub sc: Tx, ac: [Tx; 2], b: [Tx; 3], med: [Tx; 2], pub out: Tx }
impl Coda {
    pub fn new(d: &wgpu::Device, dis: (u32, u32)) -> Self {
        let m = |k: u32| mk(d, (dis.0 / k).max(4), (dis.1 / k).max(4), F16);
        Self { dis, sc: m(1), ac: [m(1), m(1)], b: [m(4), m(4), m(4)], med: [mk(d, 8, 8, F16), mk(d, 1, 1, F16)], out: mk(d, dis.0, dis.1, OUTF) }
    }
    pub fn finisci(&mut self, kit: &mut Kit, g: &mut Ctx, base: usize, f: &Fine) {
        let (med, scia, giu, sfo, fin) = (base, base + 1, base + 2, base + 3, base + 4);
        let dis = self.dis;
        kit.pass(g, scia, &self.ac[1].view, &[&self.sc.view, &self.ac[0].view], &[if f.scia > 0.01 { f.scia.powf((f.passo * 60.0).max(0.2)) as f32 } else { 0.0 }, 0.0, 0.0, 0.0]);
        self.ac.swap(0, 1);
        let (w, h) = (self.b[0].w as f32, self.b[0].h as f32);
        kit.pass(g, giu, &self.b[0].view, &[&self.ac[0].view], &[1.0 / dis.0 as f32, 1.0 / dis.1 as f32, 0.0, 0.0]);
        kit.pass(g, med, &self.med[0].view, &[&self.b[0].view], &[8.0, 0.0, 0.0, 0.0]);
        kit.pass(g, med, &self.med[1].view, &[&self.med[0].view], &[1.0, 0.0, 0.0, 0.0]);
        if f.bag > 0.01 {
            let k = (h / 200.0).max(1.0);
            for (a, b, d) in [(0, 1, [k / w, 0.0]), (1, 2, [0.0, k / h]), (2, 1, [k * 2.4 / w, 0.0]), (1, 2, [0.0, k * 2.4 / h])] { kit.pass(g, sfo, &self.b[b].view, &[&self.b[a].view], &[d[0], d[1], 0.0, 0.0]); }
        }
        let j = f.scossa * 0.03;
        let u = [f.bag, f.sep * dis.0.min(dis.1) as f64 / 1080.0, f.cont, f.grana, f.vign, f.lim, f.caso[2] as f64, f.zoom, (f.caso[0] as f64 - 0.5) * j, (f.caso[1] as f64 - 0.5) * j, dis.0 as f64, dis.1 as f64].map(|x| x as f32);
        kit.pass(g, fin, &self.out.view, &[&self.ac[0].view, &self.b[2].view, &self.med[1].view], &u);
    }
}

/// un colore della palette, girato di tinta (radianti) e invertito nei complementari
pub fn colore(v: [f32; 3], a: f32, inv: bool) -> [f32; 4] {
    let mut v = v;
    if a != 0.0 {
        let (s, c) = a.sin_cos();
        let k = 0.57735;
        let d = k * (v[0] + v[1] + v[2]) * k * (1.0 - c);
        v = [v[0] * c + k * (v[2] - v[1]) * s + d, v[1] * c + k * (v[0] - v[2]) * s + d, v[2] * c + k * (v[1] - v[0]) * s + d];
    }
    if inv { let s = v[0].max(v[1]).max(v[2]) + v[0].min(v[1]).min(v[2]); v = v.map(|x| s - x); }
    let v = v.map(|x| x.clamp(0.0, 1.0));
    [v[0], v[1], v[2], 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colori_girati() {
        assert_eq!(colore([1.0, 0.0, 0.0], 0.0, true), [0.0, 1.0, 1.0, 0.0]);
        let c = colore([1.0, 0.0, 0.0], 120f32.to_radians(), false);
        assert!(c[1] > 0.99 && c[0] < 0.01, "{c:?}");
    }

    #[test]
    fn shader_validi() {
        for p in passi() {
            let m = naga::front::wgsl::parse_str(&p.src).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap_or_else(|e| panic!("{}: {}", p.fs, e.emit_to_string(&p.src)));
        }
    }
}
