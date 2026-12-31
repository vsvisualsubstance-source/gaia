//! Compositore GPU (wgpu): la stessa catena della Regia web (plancia/regia/index.html), sulla GPU.
//!
//!   canale  : sorgente (video NV12 o generatore) -> zoom/rotazione/deformazione/rumore -> filtri
//!             colore (hue-rotate, invert, blur, brightness, contrast, saturate)   [renderSource, buildFx, fxStr]
//!   bus A/B : i canali del bus uno sopra l'altro con fader e blend mode          [composeBus]
//!   PGM     : transizione A->B col crossfader, poi i canali T sopra, poi master  [transition]
//!   uscite  : una finestra per monitor; ritaglio, bordi sfumati, specchio, luminosita' e maglia del
//!             mapping (omografia + griglia)                                    [renderWarp, mapping.rs]
//!
//! Tutte le texture intermedie sono RGBA8 "in gamma" come i canvas del browser, cosi' blend e
//! dissolvenze vengono uguali alla Regia. Le superfici delle finestre sono non sRGB per lo stesso motivo.

use crate::engine::{ChanDraw, OutCfg, Scene, hsl};
use gaia_link::maschere::Maschera;
use crate::mapping::{self, Map};
use crate::player::Frame;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use winit::window::Window;

const COMMON: &str = r#"
const TAU: f32 = 6.2831853;
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@group(0) @binding(0) var t0: texture_2d<f32>;
@group(0) @binding(1) var t1: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
fn hsl(h: f32, s: f32, l: f32) -> vec3<f32> {
    let hh = fract(h / 360.0);
    let k = (vec3<f32>(0.0, 8.0, 4.0) + hh * 12.0) % vec3<f32>(12.0);
    let a = s * min(l, 1.0 - l);
    return l - a * clamp(min(k - 3.0, 9.0 - k), vec3<f32>(-1.0), vec3<f32>(1.0));
}
fn hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.3, 0.59, 0.11)); }
fn clipc(c: vec3<f32>) -> vec3<f32> {
    let l = lum(c);
    let n = min(c.r, min(c.g, c.b));
    let x = max(c.r, max(c.g, c.b));
    var o = c;
    if (n < 0.0) { o = l + (o - l) * l / max(l - n, 1e-5); }
    if (x > 1.0) { o = l + (o - l) * (1.0 - l) / max(x - l, 1e-5); }
    return o;
}
fn setlum(c: vec3<f32>, l: f32) -> vec3<f32> { return clipc(c + (l - lum(c))); }
fn satf(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
fn setsat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    if (mx > mn) { return (c - mn) * s / (mx - mn); }
    return vec3<f32>(0.0);
}
// blend mode del canvas (W3C compositing): b = sotto, s = sopra
fn blendf(m: i32, b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    var r = s;
    let one = vec3<f32>(1.0);
    let half = vec3<f32>(0.5);
    switch m {
        case 1: { r = min(b + s, one); }
        case 2: { r = b + s - b * s; }
        case 3: { r = b * s; }
        case 4: { r = select(one - 2.0 * (one - b) * (one - s), 2.0 * b * s, b <= half); }
        case 5: { r = abs(b - s); }
        case 6: { r = b + s - 2.0 * b * s; }
        case 7: { r = max(b, s); }
        case 8: { r = min(b, s); }
        case 9: { r = select(select(min(one, b / max(one - s, vec3<f32>(1e-5))), one, s >= one), vec3<f32>(0.0), b <= vec3<f32>(0.0)); }
        case 10: { r = select(select(one - min(one, (one - b) / max(s, vec3<f32>(1e-5))), vec3<f32>(0.0), s <= vec3<f32>(0.0)), one, b >= one); }
        case 11: { let s2 = 2.0 * s - one; r = select(b + s2 - b * s2, b * 2.0 * s, s <= half); }
        case 12: {
            let d = select(sqrt(b), ((16.0 * b - 12.0) * b + 4.0) * b, b <= vec3<f32>(0.25));
            r = select(b + (2.0 * s - one) * (d - b), b - (one - 2.0 * s) * b * (one - b), s <= half);
        }
        case 13: { r = setlum(setsat(s, satf(b)), lum(b)); }
        case 14: { r = setlum(setsat(b, satf(s)), lum(b)); }
        case 15: { r = setlum(s, lum(b)); }
        case 16: { r = setlum(b, lum(s)); }
        case 17: { r = min(b + s * 0.5, one); }
        case 18: { r = mix(b, abs(b - s), 0.5); }
        case 19: { r = max(b - s, vec3<f32>(0.0)); }
        default: { r = s; }
    }
    return clamp(r, vec3<f32>(0.0), one);
}
"#;

const SH_CH: &str = r#"
// a: gen, t, hue, aspect | b: scala video xy, zoom, rotazione (rad) | c: deform, dfreq, noise, seme
// d: hue-rotate (gradi), invert, brightness %, contrast % | e: saturate %, blur px, altezza px, upscaler | f: colore
// g: ritaglio della sorgente (sinistra, sopra, larghezza, altezza rimaste, in frazioni)
struct U { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, e: vec4<f32>, f: vec4<f32>, g: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;

// luma di un texel (coordinate intere, bordi ripetuti)
fn yl(p: vec2<i32>, d: vec2<i32>) -> f32 { return textureLoad(t0, clamp(p, vec2<i32>(0), d - vec2<i32>(1)), 0).r; }
fn cr(x: f32) -> vec4<f32> {
    // pesi Catmull-Rom dei 4 texel attorno a x (0..1 fra il secondo e il terzo)
    let x2 = x * x;
    let x3 = x2 * x;
    return vec4<f32>(-0.5 * x3 + x2 - 0.5 * x, 1.5 * x3 - 2.5 * x2 + 1.0, -1.5 * x3 + 2.0 * x2 + 0.5 * x, 0.5 * x3 - 0.5 * x2);
}
// upscaler (sorgente piu' piccola dell'uscita): luma bicubica Catmull-Rom senza aloni (limitata ai
// 4 texel vicini, come EASU di FSR), poi nitidezza adattiva al contrasto (CAS di AMD FidelityFX)
// sui vicini a un texel. La crominanza resta bilineare (l'occhio vede il dettaglio nella luma).
fn y_up(v: vec2<f32>, sharp: f32) -> f32 {
    let di = vec2<i32>(textureDimensions(t0));
    let d = vec2<f32>(di);
    let p = v * d - vec2<f32>(0.5);
    let b = vec2<i32>(floor(p));
    let f = p - floor(p);
    let wx = cr(f.x);
    let wy = cr(f.y);
    var y = 0.0;
    for (var j = 0; j < 4; j++) {
        var row = 0.0;
        for (var i = 0; i < 4; i++) { row += wx[i] * yl(b + vec2<i32>(i - 1, j - 1), di); }
        y += wy[j] * row;
    }
    let a0 = yl(b, di);
    let a1 = yl(b + vec2<i32>(1, 0), di);
    let a2 = yl(b + vec2<i32>(0, 1), di);
    let a3 = yl(b + vec2<i32>(1, 1), di);
    y = clamp(y, min(min(a0, a1), min(a2, a3)), max(max(a0, a1), max(a2, a3)));
    if (sharp <= 0.001) { return y; }
    let px = 1.0 / d;
    let n = textureSampleLevel(t0, smp, v - vec2<f32>(0.0, px.y), 0.0).r;
    let s = textureSampleLevel(t0, smp, v + vec2<f32>(0.0, px.y), 0.0).r;
    let e = textureSampleLevel(t0, smp, v + vec2<f32>(px.x, 0.0), 0.0).r;
    let w = textureSampleLevel(t0, smp, v - vec2<f32>(px.x, 0.0), 0.0).r;
    let mn = min(y, min(min(n, s), min(e, w)));
    let mx = max(y, max(max(n, s), max(e, w)));
    let amp = sqrt(clamp(min(mn, 1.0 - mx) / max(mx, 0.0001), 0.0, 1.0));
    let wgt = -amp / mix(8.0, 4.5, sharp);
    return clamp((y + wgt * (n + s + e + w)) / (1.0 + 4.0 * wgt), 0.0, 1.0);
}
fn video(q: vec2<f32>) -> vec3<f32> {
    let v0 = (q - vec2<f32>(0.5)) * u.b.xy + vec2<f32>(0.5);
    // ritaglio: 0..1 dell'area rimasta -> coordinate nel frame intero
    let v = u.g.xy + v0 * u.g.zw;
    var rgb: vec3<f32>;
    if (u.e.w < -0.5) {
        // upscaler NVIDIA: t0 e' gia' RGB, ingrandito alla dimensione in cui il video e' disegnato
        rgb = textureSampleLevel(t0, smp, v, 0.0).rgb;
    } else {
        var yr = textureSampleLevel(t0, smp, v, 0.0).r;
        // u.e.w: upscaler (0 spento, poi 1 + nitidezza); solo se la sorgente e' ingrandita
        if (u.e.w > 0.5 && u.b.y * u.g.w * f32(textureDimensions(t0).y) < u.e.z * 0.95) { yr = y_up(v, u.e.w - 1.0); }
        let y = (yr - 16.0 / 255.0) * (255.0 / 219.0);
        let c = (textureSampleLevel(t1, smp, v, 0.0).rg - vec2<f32>(128.0 / 255.0)) * (255.0 / 224.0);
        rgb = clamp(vec3<f32>(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let inside = all(v0 >= vec2<f32>(0.0)) && all(v0 <= vec2<f32>(1.0));
    return select(vec3<f32>(0.0), rgb, inside); // fitDraw: fondo nero
}
fn g_plasma(q: vec2<f32>, t: f32, hue: f32) -> vec3<f32> {
    let x = q.x * 128.0;
    let y = q.y * 72.0;
    let cx = 64.0 + 30.0 * sin(t * 0.37);
    let cy = 36.0 + 20.0 * cos(t * 0.29);
    let v = sin(x * 0.09 + t) + sin(y * 0.11 - t * 1.3) + sin((x + y) * 0.06 + t * 0.7) + sin(length(vec2<f32>(x - cx, y - cy)) * 0.15 - t * 1.1);
    let a = v * 1.2 + hue * 0.017453293;
    return (128.0 + 127.0 * sin(vec3<f32>(a, a + 2.094, a + 4.189))) / 255.0;
}
fn g_tunnel(p: vec2<f32>, W: f32, H: f32, t: f32, hue: f32) -> vec3<f32> {
    let c = vec2<f32>(W * 0.5 + sin(t * 0.5) * W * 0.06, H * 0.5 + cos(t * 0.4) * H * 0.06);
    let R = length(vec2<f32>(W, H)) * 0.6;
    let sp = 70.0;
    let ph = sp * fract(t * 90.0 / sp);
    let d = distance(p, c);
    let k = floor((d - ph) / sp);
    var col = vec3<f32>(0.0);
    for (var j = 0; j < 2; j++) {
        let r = ph + (k + f32(j)) * sp;
        if (r >= ph - 0.01 && r < R) {
            let q = r / R;
            let lw = max(1.0, 2.0 + q * 22.0);
            col = mix(col, hsl(hue + q * 120.0, 0.9, 0.35 + 0.4 * q), clamp(lw * 0.5 - abs(d - r) + 0.5, 0.0, 1.0));
        }
    }
    return col;
}
fn g_bars(p: vec2<f32>, W: f32, t: f32, hue: f32) -> vec3<f32> {
    let bw = W / 12.0;
    let ph = 2.0 * fract(t * 0.3);
    let i = floor(p.x / bw - ph);
    if (i - 2.0 * floor(i * 0.5) > 0.5) { return vec3<f32>(6.0 / 255.0); }
    return hsl(hue, 0.85, 0.55);
}
fn g_gradient(p: vec2<f32>, W: f32, H: f32, t: f32, hue: f32) -> vec3<f32> {
    let a = t * 0.25;
    let r = vec2<f32>(cos(a) * W * 0.6, sin(a) * H * 0.6);
    let p0 = vec2<f32>(W, H) * 0.5 - r;
    let d = 2.0 * r;
    let s = clamp(dot(p - p0, d) / max(dot(d, d), 1e-5), 0.0, 1.0);
    let c0 = hsl(hue + sin(t * 0.3) * 30.0, 0.85, 0.5);
    let c1 = hsl(hue + 120.0, 0.8, 0.4);
    let c2 = hsl(hue + 240.0 + cos(t * 0.2) * 30.0, 0.85, 0.55);
    if (s < 0.5) { return mix(c0, c1, s * 2.0); }
    return mix(c1, c2, s * 2.0 - 1.0);
}
fn g_grid(p: vec2<f32>, W: f32, H: f32, t: f32, hue: f32) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    let hz = H * 0.42;
    let sr = H * 0.22;
    if (p.y <= hz && distance(p, vec2<f32>(W * 0.5, hz)) <= sr) {
        col = mix(hsl(hue + 40.0, 0.95, 0.6), hsl(hue - 20.0, 0.95, 0.48), clamp((p.y - (hz - sr)) / sr, 0.0, 1.0));
    }
    if (p.y >= hz) {
        let span = H - hz;
        let ph = fract(t * 0.5);
        let f = sqrt((p.y - hz) / span);
        var dm = 1e9;
        let i0 = round(f * 22.0 - ph);
        for (var k = -1; k <= 1; k++) {
            let i = clamp(i0 + f32(k), 0.0, 21.0);
            let fi = (i + ph) / 22.0;
            dm = min(dm, abs(p.y - (hz + span * fi * fi)));
        }
        let s = (p.y - hz) / span;
        let unit = W * (0.02 + 0.14 * s);
        let j = clamp(round((p.x - W * 0.5) / unit), -16.0, 16.0);
        let slope = j * W * 0.14 / span;
        dm = min(dm, abs(p.x - (W * 0.5 + j * unit)) / sqrt(1.0 + slope * slope));
        col = mix(col, hsl(hue + 200.0, 0.9, 0.62), clamp(1.5 - dm, 0.0, 1.0));
    }
    return col;
}
fn g_testcard(p: vec2<f32>, W: f32, H: f32, hue: f32) -> vec3<f32> {
    var cols = array<vec3<f32>, 7>(vec3<f32>(0.753, 0.753, 0.753), vec3<f32>(0.753, 0.753, 0.0), vec3<f32>(0.0, 0.753, 0.753), vec3<f32>(0.0, 0.753, 0.0),
                                   vec3<f32>(0.753, 0.0, 0.753), vec3<f32>(0.753, 0.0, 0.0), vec3<f32>(0.0, 0.0, 0.753));
    var col: vec3<f32>;
    if (p.y < H * 0.67) { col = cols[min(u32(max(floor(p.x / W * 7.0), 0.0)), 6u)]; }
    else { col = vec3<f32>(round(clamp(floor(p.x / W * 8.0), 0.0, 7.0) / 7.0 * 255.0) / 255.0); }
    let cell = H / 9.0;
    let ox = (W * 0.5) % cell;
    let oy = (H * 0.5) % cell;
    let dx = abs(fract((p.x - ox) / cell + 0.5) - 0.5) * cell;
    let dy = abs(fract((p.y - oy) / cell + 0.5) - 0.5) * cell;
    col = mix(col, vec3<f32>(1.0), 0.6 * clamp(1.0 - min(dx, dy), 0.0, 1.0));
    let lw = max(2.0, H / 240.0);
    let db = min(min(p.x, W - p.x), min(p.y, H - p.y));
    var m = clamp(lw * 0.5 - abs(db - 1.0) + 0.5, 0.0, 1.0);
    m = max(m, clamp(lw * 0.5 - abs(distance(p, vec2<f32>(W, H) * 0.5) - H * 0.44) + 0.5, 0.0, 1.0));
    m = max(m, clamp(lw * 0.5 - abs(p.x - W * 0.5) + 0.5, 0.0, 1.0));
    m = max(m, clamp(lw * 0.5 - abs(p.y - H * 0.5) + 0.5, 0.0, 1.0));
    col = mix(col, vec3<f32>(1.0), m);
    let fs = H * 0.075;
    if (abs(p.x - W * 0.5) < fs * 3.6 && abs(p.y - H * 0.5) < fs * 1.25) {
        col = vec3<f32>(0.0);
        if (abs(p.y - (H * 0.5 + fs * 0.6)) < fs * 0.18 && abs(p.x - W * 0.5) < fs * 2.6) { col = hsl(hue, 0.9, 0.65); }
    }
    return col;
}
fn gen(q: vec2<f32>) -> vec3<f32> {
    let g = i32(u.a.x + 0.5);
    let t = u.a.y;
    let hue = u.a.z;
    let H = 720.0;
    let W = u.a.w * H;
    let p = q * vec2<f32>(W, H);
    var c = vec3<f32>(0.0);
    switch g {
        case 2: { c = u.f.rgb; }
        case 3: { c = g_testcard(p, W, H, hue); }
        case 4: { c = g_bars(p, W, t, hue); }
        case 5: { c = g_gradient(p, W, H, t, hue); }
        case 6: { c = g_plasma(q, t, hue); }
        case 7: { c = g_tunnel(p, W, H, t, hue); }
        case 8: { c = g_grid(p, W, H, t, hue); }
        case 9: {
            let fr = floor(t * 30.0);
            let v = pow(hash(floor(q * vec2<f32>(192.0, 108.0)) + vec2<f32>(fr * 1.7, fr * 9.2)), 1.4);
            c = v * (0.45 + hsl(hue, 0.7, 0.6) * 0.55);
        }
        case 10: { c = select(vec3<f32>(0.0), vec3<f32>(1.0), fract(floor(t * 12.0) * 0.5) < 0.25); }
        case 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23: { c = textureSampleLevel(t0, smp, q, 0.0).rgb; }
        default: { c = vec3<f32>(0.0); }
    }
    return c;
}
fn src(q: vec2<f32>) -> vec3<f32> {
    if (u.a.x < 0.5) { return video(q); }
    return gen(q);
}
@fragment fn fs_ch(i: VOut) -> @location(0) vec4<f32> {
    let ao = u.a.w;
    let t = u.a.y;
    // zoom e rotazione attorno al centro (buildFx: translate, rotate, scale)
    var P = (i.uv - vec2<f32>(0.5)) * vec2<f32>(ao, 1.0);
    let cr = cos(-u.b.w);
    let sr = sin(-u.b.w);
    P = vec2<f32>(cr * P.x - sr * P.y, sr * P.x + cr * P.y) / max(u.b.z, 0.001);
    var q = P / vec2<f32>(ao, 1.0) + vec2<f32>(0.5);
    let def = u.c.x;
    let fr = u.c.y;
    let nz = u.c.z;
    let seed = u.c.w;
    if (def >= 0.002) {
        // deformazione a fasce orizzontali (80 come la Regia)
        let row = floor(q.y * 80.0) / 80.0;
        let amp = def * 0.12;
        let off = sin(row * fr * TAU + t * 2.5) * amp + sin(row * fr * 2.7 * TAU - t * 1.7) * amp * 0.35;
        let sc = 1.0 + sin(row * fr * TAU * 0.5 + t) * def * 0.15;
        q.x = (q.x - off + (sc - 1.0) * 0.5) / sc;
    }
    if (nz >= 0.002) {
        // strappi orizzontali del rumore
        let band = floor(i.uv.y * 50.0);
        if (hash(vec2<f32>(band, seed)) < nz * nz * 0.16) { q.x += (hash(vec2<f32>(band + 0.5, seed)) - 0.5) * 0.15 * nz; }
    }
    let inside = all(q >= vec2<f32>(0.0)) && all(q <= vec2<f32>(1.0));
    var c: vec3<f32>;
    // la sorgente si chiama una volta sola: il blur e' un passaggio a parte (SH_BLUR). Chiamarla 13
    // volte qui duplicava tutti i generatori nello shader e la sua compilazione rallentava l'avvio
    c = src(q);
    if (nz >= 0.002) {
        let n = hash(floor(i.uv * vec2<f32>(320.0, 180.0)) + seed * vec2<f32>(13.1, 7.7));
        c = mix(c, blendf(4, c, vec3<f32>(n)), min(1.0, nz * 1.2));
        let n2 = hash(floor(i.uv * vec2<f32>(140.0, 80.0)) + seed * vec2<f32>(3.3, 5.9));
        c = mix(c, vec3<f32>(n2), nz * nz * 0.55);
    }
    // filtri colore nell'ordine del CSS: hue-rotate, invert, brightness, contrast, saturate
    let ha = u.d.x * 0.017453293;
    let ca = cos(ha);
    let sa = sin(ha);
    if (abs(u.d.x) > 0.01) {
        c = clamp(vec3<f32>(
            dot(c, vec3<f32>(0.213 + ca * 0.787 - sa * 0.213, 0.715 - ca * 0.715 - sa * 0.715, 0.072 - ca * 0.072 + sa * 0.928)),
            dot(c, vec3<f32>(0.213 - ca * 0.213 + sa * 0.143, 0.715 + ca * 0.285 + sa * 0.140, 0.072 - ca * 0.072 - sa * 0.283)),
            dot(c, vec3<f32>(0.213 - ca * 0.213 - sa * 0.787, 0.715 - ca * 0.715 + sa * 0.715, 0.072 + ca * 0.928 + sa * 0.072))), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    c = mix(c, vec3<f32>(1.0) - c, u.d.y);
    c = clamp(c * u.d.z / 100.0, vec3<f32>(0.0), vec3<f32>(1.0));
    c = clamp((c - 0.5) * u.d.w / 100.0 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    let s = u.e.x / 100.0;
    c = clamp(vec3<f32>(
        dot(c, vec3<f32>(0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s)),
        dot(c, vec3<f32>(0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s)),
        dot(c, vec3<f32>(0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s))), vec3<f32>(0.0), vec3<f32>(1.0));
    var alpha = select(0.0, 1.0, inside);
    if (abs(u.a.x - 12.0) < 0.5) { alpha *= textureSampleLevel(t0, smp, q, 0.0).a; } // testo: sfondo trasparente
    return vec4<f32>(c, alpha);
}
"#;

const SH_PTS: &str = r#"
// particelle: un quadratino per punto (fillRect della Regia). col: colore | sz: lato in 0..1 (x, y)
struct U { col: vec4<f32>, sz: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@vertex fn vs_pts(@builtin(vertex_index) vi: u32, @location(0) p: vec2<f32>) -> VOut {
    let c = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
    let q = p + c * u.sz.xy;
    var o: VOut;
    o.pos = vec4<f32>(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
    o.uv = q;
    return o;
}
@fragment fn fs_pts(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(u.col.rgb, 1.0); }
"#;

// upscaler NVIDIA: lega l'ingresso come texture e l'uscita come storage, cosi' wgpu le porta negli
// stati che NGX si aspetta (SRV e UAV). Non scrive niente: conta solo il bind group
const SH_RTX_STATES: &str = r#"
@group(0) @binding(0) var s: texture_2d<f32>;
@group(0) @binding(1) var d: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) g: vec3<u32>) {
    if (g.x > 100000u) { textureStore(d, vec2<i32>(0, 0), textureLoad(s, vec2<i32>(0, 0), 0)); }
}
"#;

const SH_NV12: &str = r#"
// upscaler NVIDIA: NV12 -> RGB (stessa conversione BT.709 a range limitato del canale)
@fragment fn fs_rgb(i: VOut) -> @location(0) vec4<f32> {
    let y = (textureSampleLevel(t0, smp, i.uv, 0.0).r - 16.0 / 255.0) * (255.0 / 219.0);
    let c = (textureSampleLevel(t1, smp, i.uv, 0.0).rg - vec2<f32>(128.0 / 255.0)) * (255.0 / 224.0);
    return vec4<f32>(clamp(vec3<f32>(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
// registrazione: RGB -> NV12 BT.709 a range limitato (come i video H.264 normali)
@fragment fn fs_y(i: VOut) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(t0, smp, i.uv, 0.0).rgb;
    return vec4<f32>(16.0 / 255.0 + dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) * 219.0 / 255.0, 0.0, 0.0, 1.0);
}
@fragment fn fs_uv(i: VOut) -> @location(0) vec4<f32> {
    // texture a meta' risoluzione: il campionamento lineare al centro fa la media dei 2x2 pixel
    let c = textureSampleLevel(t0, smp, i.uv, 0.0).rgb;
    let y = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(128.0 / 255.0 + (c.b - y) / 1.8556 * 224.0 / 255.0, 128.0 / 255.0 + (c.r - y) / 1.5748 * 224.0 / 255.0, 0.0, 1.0);
}
"#;

/// richiesta di un frame da registrare: sorgente (pgm, A, B, c<n>, o<id uscita>), dimensioni, tempo
pub struct RecReq {
    pub src: String,
    pub w: u32,
    pub h: u32,
    pub pts: f64,
}

/// texture e buffer della registrazione; slot: (buffer, stato 0 libero/1 in lettura/2 pronto, pts)
struct RecGpu {
    w: u32,
    h: u32,
    src: Tex,
    y: Tex,
    uv: Tex,
    ybpr: u32,
    uvbpr: u32,
    slots: Vec<(wgpu::Buffer, Arc<AtomicU8>, f64)>,
}

/// particelle di un canale (GEN.particles della Regia): 700 punti che seguono un campo di flusso,
/// scie che sfumano del 10% a ogni frame
struct Parts {
    pts: Vec<[f32; 2]>,
    trail: [Tex; 2],
    cur: usize,
    last_t: f32,
    vbuf: wgpu::Buffer,
    res: (u32, u32),
}
const NPTS: usize = 700;

const SH_BLUR: &str = r#"
// blur(px) del CSS sulla texture del canale, approssimato con 13 campioni su due cerchi. a: raggio in uv
struct U { a: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    let r = u.a.xy;
    var c = textureSampleLevel(t0, smp, i.uv, 0.0) * 0.2;
    for (var k = 0; k < 6; k++) {
        let a = f32(k) * TAU / 6.0;
        c += textureSampleLevel(t0, smp, i.uv + vec2<f32>(cos(a), sin(a)) * r * 0.9, 0.0) * 0.08;
        c += textureSampleLevel(t0, smp, i.uv + vec2<f32>(cos(a + 0.52), sin(a + 0.52)) * r * 1.9, 0.0) * 0.0533;
    }
    return c;
}
"#;

const SH_DEPTH: &str = r#"
// profondita' e stereoscopia (22/12), dopo il canale (e il blur). La profondita' e' finta: la
// luminosita' sfocata appena (chiaro = vicino), cosi' funziona su ogni sorgente, NDI e camera comprese.
// a: quanto, stile (0 Kinect, 1 linee, 2 punti), aspetto, tempo | b: texel xy, stereo, modo stereo
struct U { a: vec4<f32>, b: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
fn dep0(q: vec2<f32>) -> f32 {
    let o = u.b.xy * 1.5;
    return (lum(textureSampleLevel(t0, smp, q, 0.0).rgb) * 2.0
        + lum(textureSampleLevel(t0, smp, q + vec2<f32>(o.x, 0.0), 0.0).rgb) + lum(textureSampleLevel(t0, smp, q - vec2<f32>(o.x, 0.0), 0.0).rgb)
        + lum(textureSampleLevel(t0, smp, q + vec2<f32>(0.0, o.y), 0.0).rgb) + lum(textureSampleLevel(t0, smp, q - vec2<f32>(0.0, o.y), 0.0).rgb)) / 6.0;
}
fn dep1(q: vec2<f32>) -> f32 {
    let o = u.b.xy * 2.0;
    return (lum(textureSampleLevel(t1, smp, q, 0.0).rgb) * 2.0
        + lum(textureSampleLevel(t1, smp, q + vec2<f32>(o.x, 0.0), 0.0).rgb) + lum(textureSampleLevel(t1, smp, q - vec2<f32>(o.x, 0.0), 0.0).rgb)
        + lum(textureSampleLevel(t1, smp, q + vec2<f32>(0.0, o.y), 0.0).rgb) + lum(textureSampleLevel(t1, smp, q - vec2<f32>(0.0, o.y), 0.0).rgb)) / 6.0;
}
// mappa della profondita' come la vede un Kinect: vicino rosso/giallo, lontano blu, a gradini,
// buchi neri sui bordi (l'ombra dell'emettitore) e dove e' troppo lontano, puntinato IR
fn kinect(q: vec2<f32>) -> vec3<f32> {
    let d = dep0(q);
    let tx = u.b.xy * 2.0;
    let g = vec2<f32>(dep0(q + vec2<f32>(tx.x, 0.0)) - dep0(q - vec2<f32>(tx.x, 0.0)), dep0(q + vec2<f32>(0.0, tx.y)) - dep0(q - vec2<f32>(0.0, tx.y)));
    // gradini su una scala allargata (il video vero sta quasi sempre fra 0.15 e 0.95)
    let st = floor(smoothstep(0.12, 0.95, d) * 40.0) / 40.0;
    var c = hsl((1.0 - st) * 270.0, 0.95, 0.3 + st * 0.28);
    let px = floor(q / u.b.xy / 2.0);
    let fr = floor(u.a.w * 30.0);
    if (length(g) > 0.12 && hash(px + vec2<f32>(fr, 3.1)) < 0.85) { c = vec3<f32>(0.0); }
    if (d < 0.05) { c = vec3<f32>(0.0); }
    if (hash(px + vec2<f32>(fr * 0.37, fr)) < 0.025) { c *= 0.25; }
    return c;
}
// linee di scansione spostate in alto dalla profondita' (rilievo alla Rutt/Etra)
fn lines(q: vec2<f32>) -> vec3<f32> {
    let N = 90.0;
    let amp = 0.14;
    let th = u.b.y * 1.3;
    var c = vec3<f32>(0.0);
    let k0 = floor(q.y * N - 1.0);
    let k1 = floor((q.y + amp) * N + 1.0);
    for (var k = k0; k <= k1; k += 1.0) {
        let yb = (k + 0.5) / N;
        if (yb < 0.0 || yb > 1.0) { continue; }
        let s = textureSampleLevel(t0, smp, vec2<f32>(q.x, yb), 0.0).rgb;
        let y = yb - dep0(vec2<f32>(q.x, yb)) * amp;
        let a = 1.0 - smoothstep(th * 0.4, th, abs(q.y - y));
        c = max(c, (s * 0.8 + vec3<f32>(0.2)) * a);
    }
    return c;
}
// punti a griglia, grandi quanto sono vicini, col colore della sorgente
fn dots(q: vec2<f32>) -> vec3<f32> {
    let n = 64.0;
    let asp = u.a.z;
    let P = q * vec2<f32>(asp, 1.0) * n;
    let cell = floor(P);
    let cq = (cell + vec2<f32>(0.5)) / n / vec2<f32>(asp, 1.0);
    let d = dep0(cq);
    let r = 0.08 + d * 0.48;
    let e = length(P - cell - vec2<f32>(0.5));
    let a = 1.0 - smoothstep(r - 0.06, r + 0.02, e);
    return textureSampleLevel(t0, smp, cq, 0.0).rgb * a * (0.6 + d * 0.6);
}
@fragment fn fs_depth(i: VOut) -> @location(0) vec4<f32> {
    let b = textureSampleLevel(t0, smp, i.uv, 0.0);
    let s = i32(u.a.y + 0.5);
    var e: vec3<f32>;
    if (s == 1) { e = lines(i.uv); } else if (s == 2) { e = dots(i.uv); } else { e = kinect(i.uv); }
    return vec4<f32>(mix(b.rgb, clamp(e, vec3<f32>(0.0), vec3<f32>(1.0)), u.a.x), b.a);
}
// stereoscopia: t0 l'immagine da mostrare, t1 da dove si legge la profondita'. Lo spostamento
// orizzontale va col (vicino - meta'): quello che e' chiaro esce dallo schermo
@fragment fn fs_stereo(i: VOut) -> @location(0) vec4<f32> {
    let sh = u.b.z * 0.03;
    if (u.b.w > 0.5) {
        // affiancato: occhio sinistro a sinistra, destro a destra, ognuno schiacciato a meta'
        let left = i.uv.x < 0.5;
        let q = vec2<f32>(select(i.uv.x - 0.5, i.uv.x, left) * 2.0, i.uv.y);
        let eye = select(-1.0, 1.0, left);
        let o = vec2<f32>(eye * sh * (dep1(q) - 0.5), 0.0);
        return textureSampleLevel(t0, smp, q + o, 0.0);
    }
    let o = vec2<f32>(sh * (dep1(i.uv) - 0.5), 0.0);
    let l = textureSampleLevel(t0, smp, i.uv + o, 0.0);
    let r = textureSampleLevel(t0, smp, i.uv - o, 0.0);
    // anaglifo a mezzo colore: rosso dall'occhio sinistro (luminosita'), verde e blu dal destro
    let ll = lum(l.rgb);
    return vec4<f32>(mix(l.r, ll, 0.5), r.g, r.b, max(l.a, r.a));
}
"#;

const SH_BL: &str = r#"
// a: blend mode, opacita', 1 = la sorgente e' opaca (la sua alfa non conta)
struct U { a: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_bl(i: VOut) -> @location(0) vec4<f32> {
    let b = textureSampleLevel(t0, smp, i.uv, 0.0).rgb;
    let s = textureSampleLevel(t1, smp, i.uv, 0.0);
    let a = u.a.y * max(s.a, u.a.z);
    let m = i32(u.a.x + 0.5);
    if (m == 1) { return vec4<f32>(min(b + s.rgb * a, vec3<f32>(1.0)), 1.0); } // lighter
    if (m == 17) { return vec4<f32>(min(b + s.rgb * a * 0.5, vec3<f32>(1.0)), 1.0); } // add50
    if (m == 19) { return vec4<f32>(max(b - s.rgb * a, vec3<f32>(0.0)), 1.0); } // subtract
    return vec4<f32>(mix(b, blendf(m, b, s.rgb), a), 1.0);
}
"#;

// il blend normale da solo: quello generico, con tutti i modi, costa molto di piu' a 4K
const SH_BL0: &str = r#"
struct U { a: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_bl0(i: VOut) -> @location(0) vec4<f32> {
    let b = textureSampleLevel(t0, smp, i.uv, 0.0).rgb;
    let s = textureSampleLevel(t1, smp, i.uv, 0.0);
    return vec4<f32>(mix(b, s.rgb, u.a.y * max(s.a, u.a.z)), 1.0);
}
@fragment fn fs_tr0(i: VOut) -> @location(0) vec4<f32> {
    let A = textureSampleLevel(t0, smp, i.uv, 0.0).rgb;
    let B = textureSampleLevel(t1, smp, i.uv, 0.0).rgb;
    return vec4<f32>(mix(A, B, u.a.x), 1.0);
}
"#;
/// dissolvenza dentro un canale, con le trasparenze. a: quanto, vecchia opaca, nuova opaca, nuova vuota
const SH_DIS: &str = r#"
struct U { a: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_dis(i: VOut) -> @location(0) vec4<f32> {
    let o = textureSampleLevel(t0, smp, i.uv, 0.0);
    let n = textureSampleLevel(t1, smp, i.uv, 0.0);
    let ao = max(o.a, u.a.y) * (1.0 - u.a.x);
    let an = max(n.a, u.a.z) * (1.0 - u.a.w) * u.a.x;
    return vec4<f32>((o.rgb * ao + n.rgb * an) / max(ao + an, 1e-5), ao + an);
}
"#;

/// foto dell'immagine vecchia di un canale che dissolve, e il risultato
#[derive(Default)]
struct Sfuma { n: u32, foto: Option<(Tex, Tex)>, opaca: bool }

/// la sorgente nello shader dei canali; quello leggero (SH_CH con questa riga cambiata) legge solo una texture
const CH_SRC: &str = "    if (u.a.x < 0.5) { return video(q); }\n    return gen(q);";

const SH_TR: &str = r#"
// a: crossfader, transizione, blend della transizione, aspetto
struct U { a: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
@fragment fn fs_tr(i: VOut) -> @location(0) vec4<f32> {
    let A = textureSampleLevel(t0, smp, i.uv, 0.0).rgb;
    let B = textureSampleLevel(t1, smp, i.uv, 0.0).rgb;
    let x = u.a.x;
    var c = mix(A, B, x);
    if (x <= 0.0) { c = A; }
    else if (x >= 1.0) { c = B; }
    else {
        switch i32(u.a.y + 0.5) {
            case 1: { c = min((1.0 - x) * A + x * B, vec3<f32>(1.0)); }
            case 2: { c = select((2.0 * x - 1.0) * B, (1.0 - 2.0 * x) * A, x < 0.5); }
            case 3: {
                let m = i32(u.a.z + 0.5);
                c = select(mix(B, blendf(m, B, A), 2.0 - 2.0 * x), mix(A, blendf(m, A, B), 2.0 * x), x < 0.5);
            }
            case 4: { c = select(A, B, i.uv.x < x); }
            case 5: { c = select(A, B, i.uv.y < x); }
            case 6: {
                let ao = u.a.w;
                c = select(A, B, length((i.uv - vec2<f32>(0.5)) * vec2<f32>(ao, 1.0)) < x * length(vec2<f32>(ao, 1.0)) * 0.5);
            }
            default: { c = mix(A, B, x); }
        }
    }
    return vec4<f32>(c, 1.0);
}
"#;

const SH_OUT: &str = r#"
// crop: x, y, w, h | feather: sinistra, destra, alto, basso | misc: specchio, luminosita', nero, griglia
// fin: larghezza e altezza dell'uscita, contrasto, 1 = maschera in t1
struct U { crop: vec4<f32>, feather: vec4<f32>, misc: vec4<f32>, fin: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
struct VI { @location(0) pos: vec4<f32>, @location(1) uv: vec2<f32> };
@vertex fn vs_out(v: VI) -> VOut {
    var o: VOut;
    o.pos = v.pos;
    o.uv = v.uv;
    return o;
}
fn rp(x: f32, w: f32) -> f32 {
    if (w <= 0.0) { return 1.0; }
    return pow(clamp(x / w, 0.0, 1.0), 1.0 / 2.2);
}
@fragment fn fs_out(i: VOut) -> @location(0) vec4<f32> {
    var uu = i.uv;
    if (u.misc.x > 0.5) { uu.x = 1.0 - uu.x; }
    var c = textureSampleLevel(t0, smp, u.crop.xy + uu * u.crop.zw, 0.0).rgb;
    c = clamp((c - 0.5) * u.fin.z + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    let a = rp(i.uv.x, u.feather.x) * rp(1.0 - i.uv.x, u.feather.y) * rp(i.uv.y, u.feather.z) * rp(1.0 - i.uv.y, u.feather.w);
    var col = c * a * u.misc.y * (1.0 - u.misc.z);
    // maschera: nelle coordinate dell'uscita, sopra a tutte le slice
    if (u.fin.w > 0.5) { col *= textureSampleLevel(t1, smp, i.pos.xy / u.fin.xy, 0.0).r; }
    // griglia del mapping (8 divisioni come la Regia): linee nelle coordinate della maglia, quindi
    // seguono prospettiva e deformazioni; spessore di circa 1 pixel sullo schermo
    let gu = i.uv * 8.0;
    let gd = abs(fract(gu + vec2<f32>(0.5)) - vec2<f32>(0.5)) / max(fwidth(gu), vec2<f32>(1e-5));
    let line = 1.0 - clamp(min(gd.x, gd.y) - 0.5, 0.0, 1.0);
    if (u.misc.w > 0.5) { col = mix(col, vec3<f32>(1.0, 0.69, 0.125), 0.7 * line); }
    return vec4<f32>(col, 1.0);
}
"#;

const SH_HND: &str = r#"
// punti del mapping: cerchi in pixel dello schermo. px: larghezza, altezza, raggio
// sel: 0 punto, 1 punto scelto; maschere in azzurro: 2 vertice, 3 scelto, 4 contorno, 5 maniglia
fn scala(s: f32) -> f32 {
    if (s > 4.5) { return 0.7; }
    if (s > 3.5) { return 0.3; }
    return select(1.0, 1.5, abs(s - 1.0) < 0.5 || abs(s - 3.0) < 0.5);
}
struct U { px: vec4<f32> };
@group(0) @binding(3) var<uniform> u: U;
struct HO { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) sel: f32 };
@vertex fn vs_h(@builtin(vertex_index) vi: u32, @location(0) p: vec2<f32>, @location(1) sel: f32) -> HO {
    let c = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u)) * 2.0 - 1.0;
    let r = u.px.z * scala(sel) + 2.0;
    let off = c * r / u.px.xy * 2.0;
    var o: HO;
    o.pos = vec4<f32>(p.x * 2.0 - 1.0 + off.x, 1.0 - p.y * 2.0 - off.y, 0.0, 1.0);
    o.q = c * r;
    o.sel = sel;
    return o;
}
@fragment fn fs_h(i: HO) -> @location(0) vec4<f32> {
    let r = u.px.z * scala(i.sel);
    let d = length(i.q);
    let ring = clamp(1.5 - abs(d - (r - 1.0)), 0.0, 1.0);
    let inside = clamp(r - d, 0.0, 1.0);
    let orange = select(vec3<f32>(1.0, 0.69, 0.125), vec3<f32>(0.22, 0.74, 0.97), i.sel > 1.5);
    let pieno = abs(i.sel - 1.0) < 0.5 || abs(i.sel - 3.0) < 0.5 || abs(i.sel - 4.0) < 0.5;
    let fill = select(vec4<f32>(0.0, 0.0, 0.0, 0.6), vec4<f32>(orange, 1.0), pieno);
    return vec4<f32>(mix(fill.rgb, orange, ring), max(fill.a * inside, ring));
}
"#;

const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// un'anteprima: texture piccola + buffer da rileggere. state: 0 libera, 1 in lettura, 2 pronta
struct Pv {
    tex: Tex,
    buf: wgpu::Buffer,
    w: u32,
    h: u32,
    bpr: u32,
    state: Arc<AtomicU8>,
}

/// texture piccole per canali e bus che si vedono solo nelle anteprime
#[derive(Default)]
struct Small {
    res: (u32, u32),
    chan: Vec<Option<Tex>>,
    bus: Vec<Tex>,
    scratch: Vec<Tex>,
}

/// misura delle anteprime: la risoluzione divisa per un intero che la divide esattamente (stesse
/// proporzioni, quindi i generatori non rifanno la simulazione), larga almeno 640 se si puo'
fn small_res(w: u32, h: u32) -> (u32, u32) {
    let k = (1..=(w / 640).max(1)).rev().find(|k| w % k == 0 && h % k == 0).unwrap_or(1);
    (w / k, h / k)
}

/// da dove si legge un'immagine del mix
#[derive(Clone, Copy, PartialEq, Debug)]
enum Src { Nero, Bus(usize), Small(usize), Chan(usize) }

struct Tex {
    tex: wgpu::Texture,
    view: wgpu::TextureView,
}

/// upscaler NVIDIA di un canale: ingresso RGBA alla risoluzione della sorgente, uscita ingrandita
struct RtxCh {
    rin: Tex,
    rout: wgpu::Texture,
    rview: wgpu::TextureView,
    states: wgpu::BindGroup,
    src: (u32, u32),
    dst: (u32, u32),
    q: i32,
    last: u64, // ultimo frame in cui era attivo
}

/// scala del video nel canale (fitDraw della Regia), come ChanDraw::fit; crop: la parte che resta
/// dopo il ritaglio (l, t, r, b) e' quella che si adatta all'uscita
fn fit_scale(ao: f32, vw: u32, vh: u32, fit: u32, crop: [f32; 4]) -> [f32; 2] {
    let (cw, chh) = crop_wh(crop);
    let r = ao / ((vw as f32 * cw) / (vh.max(1) as f32 * chh).max(1.0));
    match fit { 1 => [r.max(1.0), (1.0 / r).max(1.0)], 2 => [1.0, 1.0], _ => [r.min(1.0), (1.0 / r).min(1.0)] }
}
/// larghezza e altezza rimaste dopo il ritaglio (frazioni del frame)
fn crop_wh(c: [f32; 4]) -> (f32, f32) { ((1.0 - c[0] - c[2]).max(0.1), (1.0 - c[1] - c[3]).max(0.1)) }

type Chiave = ((u32, u32), Vec<Maschera>);

/// quello che resta sulla scheda per ogni uscita: maglie delle slice e texture delle maschere.
/// Le maschere le disegna un filo a parte (fino a 30 ms): intanto l'uscita tiene quella di prima
#[derive(Default)]
struct UscGpu {
    maglie: Vec<(Map, wgpu::Buffer)>,
    mk: Option<Tex>,
    chiesta: Option<Chiave>,
    /// com'era l'ultima volta che si e' disegnata: resta cosi' finche' la prima maschera non e' pronta
    vista: Option<OutCfg>,
}

/// il filo che disegna le maschere: chiede (uscita, chiave), risponde coi punti. Se trascinando ne
/// arrivano piu' d'una, conta l'ultima di ogni uscita
struct Mascheraio {
    chiedi: std::sync::mpsc::Sender<(i64, Chiave)>,
    pronte: std::sync::mpsc::Receiver<(i64, (u32, u32), Vec<u8>)>,
}

impl Mascheraio {
    fn new() -> Self {
        let (chiedi, da_fare) = std::sync::mpsc::channel::<(i64, Chiave)>();
        let (manda, pronte) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("maschere".into()).spawn(move || {
            while let Ok(prima) = da_fare.recv() {
                let mut coda = vec![prima];
                for (id, k) in da_fare.try_iter() {
                    coda.retain(|c| c.0 != id);
                    coda.push((id, k));
                }
                for (id, ((w, h), mk)) in coda {
                    if let Some(px) = gaia_link::maschere::disegna(&mk, w as usize, h as usize) {
                        if manda.send((id, (w, h), px)).is_err() { return; }
                    }
                }
            }
        });
        Mascheraio { chiedi, pronte }
    }
}

/// una finestra d'uscita (un monitor)
pub struct Win {
    pub id: i64,
    pub mon: String,
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// righe della finestra sotto il bordo dello schermo (`SBORDO` a tutto schermo): non si disegnano
    sbordo: u32,
}

/// La finestra a tutto schermo e' un pixel piu' alta del monitor. Se lo copre esatto Windows consegna i
/// frame diretti e segue i "59 Hz" tondi che dichiara, non i 59,94 veri: un refresh perso ogni 1,06 s
/// anche a riposo (prova sul proiettore, 28/12/2026). Cosi' di solito passa dal compositore e non ne
/// perde; non e' una garanzia: 1 avvio su 10 e' rimasto a 59,0 (Windows sceglie da solo).
pub const SBORDO: u32 = 1;

impl Win {
    /// parte che si vede sullo schermo
    pub fn size(&self) -> (u32, u32) { (self.config.width, self.config.height.saturating_sub(self.sbordo).max(1)) }
}

/// tempi della scheda video per tappa di un frame (generatori, canali, mix, anteprime, uscite)
struct Timer {
    qs: wgpu::QuerySet,
    res: wgpu::Buffer,
    rd: Vec<(wgpu::Buffer, Arc<AtomicU8>)>, // 0 libero, 1 in lettura, 2 pronto
    period: f64,                            // ns per scatto
    sum: [f64; TAPPE],
    n: u32,
    /// Protezione fps: canali misurati in ogni buffer di `rd`, poi somme dall'ultima richiesta
    chi: Vec<Vec<usize>>,
    ps: f64,
    pn: u32,
    pc: std::collections::HashMap<usize, (f64, u32)>,
}
const TAPPE: usize = 5;
/// Tessuti misurati uno per uno (due tempi ciascuno, dopo quelli delle tappe)
const PROVE: usize = 16;

impl Timer {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS) { return None; }
        let k = (TAPPE + 1 + PROVE * 2) as u32;
        let size = k as u64 * 8;
        Some(Self {
            qs: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("tempi"), ty: wgpu::QueryType::Timestamp, count: k }),
            res: device.create_buffer(&wgpu::BufferDescriptor { label: Some("tempi"), size, usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false }),
            rd: (0..3).map(|_| (device.create_buffer(&wgpu::BufferDescriptor { label: Some("tempi"), size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), Arc::new(AtomicU8::new(0)))).collect(),
            period: queue.get_timestamp_period() as f64,
            sum: [0.0; TAPPE],
            n: 0,
            chi: vec![Vec::new(); 3],
            ps: 0.0,
            pn: 0,
            pc: Default::default(),
        })
    }

    fn collect(&mut self) {
        for ((buf, st), chi) in self.rd.iter().zip(&self.chi) {
            if st.load(Ordering::Acquire) != 2 { continue; }
            if let Ok(v) = buf.get_mapped_range(..) {
                let t: Vec<u64> = v.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
                for i in 0..TAPPE { self.sum[i] += t[i + 1].saturating_sub(t[i]) as f64 * self.period / 1e6; }
                self.n += 1;
                let ms = |a: usize, b: usize| t[b].saturating_sub(t[a]) as f64 * self.period / 1e6;
                self.ps += ms(0, TAPPE);
                self.pn += 1;
                for (i, ch) in chi.iter().enumerate() {
                    let e = self.pc.entry(*ch).or_default();
                    (e.0, e.1) = (e.0 + ms(TAPPE + 1 + i * 2, TAPPE + 2 + i * 2), e.1 + 1);
                }
            }
            buf.unmap();
            st.store(0, Ordering::Release);
        }
    }
}

pub struct Comp {
    timer: Option<Timer>,
    /// misura i Tessuti uno per uno (Protezione fps accesa)
    pub misura: bool,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    pl: wgpu::PipelineLayout,
    smp: wgpu::Sampler,
    p_ch: wgpu::RenderPipeline,
    p_tx: wgpu::RenderPipeline,  // canale da una texture (generatori con la loro, testo, particelle)
    p_bl: wgpu::RenderPipeline,
    p_bl0: wgpu::RenderPipeline, // blend normale
    p_tr0: wgpu::RenderPipeline, // dissolvenza
    p_dis: wgpu::RenderPipeline,
    sfuma: Vec<Sfuma>,
    libere: Vec<(Tex, Tex)>, // texture delle dissolvenze finite, per le prossime
    p_tr: wgpu::RenderPipeline,
    p_blur: wgpu::RenderPipeline,
    p_depth: wgpu::RenderPipeline,
    p_stereo: wgpu::RenderPipeline,
    scratch: Vec<Tex>, // canale prima di blur, profondita' e stereo (passaggi in fila)
    p_pts: wgpu::RenderPipeline,
    p_y: wgpu::RenderPipeline,
    p_uv: wgpu::RenderPipeline,
    p_rgb: wgpu::RenderPipeline,
    st_bgl: wgpu::BindGroupLayout,
    p_st: wgpu::ComputePipeline,
    vsr: Option<crate::rtx::Vsr>,
    rtx: Vec<Option<RtxCh>>,
    fresh: Vec<bool>, // frame nuovo caricato dall'ultimo render, per canale
    rec: Option<RecGpu>,
    rec_ready: Vec<(Vec<u8>, f64)>,
    pub rec_drops: u64,
    parts: HashMap<usize, Parts>,
    tes: crate::tessuto::Gpu,
    cde: crate::corde::Gpu,
    crs: crate::creste::Gpu,
    lava: crate::lava::Gpu,
    pub cel: crate::cellule::Gpu,
    pub tst: crate::testi::Gpu,
    pub vel: crate::veli::Gpu,
    pub cd2: crate::corde2::Gpu,
    pub cr2: crate::creste2::Gpu,
    pub ril: crate::rilievo::Gpu,
    pub lne: crate::linee::Gpu,
    pub rtt: crate::rette::Gpu,
    pub flu: crate::fluido::Gpu,
    pub dat: crate::dati::Gpu,
    pub prc: crate::processi::Gpu,
    pub gri: crate::griglie::Gpu,
    pub plx: crate::plexus::Gpu,
    pub wfr: crate::wireframe::Gpu,
    pub cri: crate::cristalli::Gpu,
    pub mic: crate::micelio::Gpu,
    pub tav: crate::tavole::Gpu,
    pub blb: crate::blob::Gpu,
    pub sp2: crate::spectra2::Gpu,
    cpx: crate::creste::Px,
    pub prg: crate::programma::Gpu,
    p_crs: wgpu::RenderPipeline,
    canvas: Vec<Option<(Tex, u32, u32)>>,
    out_shader: wgpu::ShaderModule,
    hnd_shader: wgpu::ShaderModule,
    p_hnd: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    p_out: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    usc: HashMap<i64, UscGpu>,
    mascheraio: Mascheraio,
    ibuf: wgpu::Buffer,
    icount: u32,
    dummy: (Tex, Tex),
    black: Tex,
    nv12: Vec<Option<(Tex, Tex, u32, u32)>>,
    chan: Vec<Option<Tex>>,
    bus: Vec<Tex>, // A0 A1 B0 B1 P0 P1
    small: Small,
    alias: Vec<Option<wgpu::TextureView>>, // canale senza passaggi in mezzo: e' la texture del generatore
    opaque: Vec<bool>,                     // il canale copre tutto il quadro (la sua alfa non conta)
    pv_drawn: Vec<bool>,                   // l'ultimo disegno del canale e' quello piccolo, per l'anteprima
    /// prove: niente scorciatoie, tutti i passaggi (per confrontare le immagini)
    pub full_path: bool,
    res: (u32, u32),
    ubufs: Vec<wgpu::Buffer>,
    upos: usize,
    frame_no: u64,
    previews: HashMap<String, Pv>,
    pv_ready: Vec<(String, u32, u32, Vec<u8>)>,
    pub wins: Vec<Win>,
    pub adapter_name: String,
    /// ultimo giro: attesa di un fotogramma libero dallo schermo, invio alla GPU e presentazione (s)
    pub attesa: f64,
    pub invio: f64,
    pub init_ms: (u128, u128), // avvio: dispositivo GPU, shader e pipeline (diagnostica)
}

fn mk_tex(device: &wgpu::Device, w: u32, h: u32, fmt: wgpu::TextureFormat, target: bool) -> Tex {
    let mut usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    if target { usage |= wgpu::TextureUsages::RENDER_ATTACHMENT; }
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    Tex { tex, view }
}

impl Comp {
    pub fn new(window: Arc<Window>, id: i64, mon: &str) -> anyhow::Result<Self> {
        let t_dev = std::time::Instant::now();
        // Windows: DirectX 12 (il backend nativo, e quello dei decoder D3D di GStreamer); altrove i default
        let backends = std::env::var("GAIA_VIDEO_BACKEND").ok().map(|b| wgpu::Backends::from_comma_list(&b))
            .unwrap_or(if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::PRIMARY });
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            // la Lava filtra le texture a 32 bit come la pagina (se no usa quelle a 16)
            required_features: adapter.features() & (wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::RG11B10UFLOAT_RENDERABLE | wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS),
            ..Default::default()
        }))?;
        let mut c = Self::build(instance, adapter, device, queue, t_dev.elapsed().as_millis());
        c.add_surface(window, surface, id, mon);
        Ok(c)
    }

    /// shader, pipeline e texture fisse, senza finestre (le prove lo usano cosi')
    fn build(instance: wgpu::Instance, adapter: wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue, dev_ms: u128) -> Self {
        let adapter_name = format!("{} ({:?})", adapter.get_info().name, adapter.get_info().backend);
        let t_pipe = std::time::Instant::now();

        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                tex_entry(0),
                tex_entry(1),
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], ..Default::default() });
        let module = |name: &str, body: &str| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(format!("{COMMON}{body}").into()) });
        let full = |m: &wgpu::ShaderModule, fs: &str| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: m, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(FMT.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let p_ch = full(&module("canale", SH_CH), "fs_ch");
        let p_bl = full(&module("blend", SH_BL), "fs_bl");
        let p_tr = full(&module("transizione", SH_TR), "fs_tr");
        debug_assert!(SH_CH.contains(CH_SRC));
        let p_tx = full(&module("canale-texture", &SH_CH.replace(CH_SRC, "    return textureSampleLevel(t0, smp, q, 0.0).rgb;")), "fs_ch");
        let m_bl0 = module("blend-normale", SH_BL0);
        let p_bl0 = full(&m_bl0, "fs_bl0");
        let p_tr0 = full(&m_bl0, "fs_tr0");
        let p_dis = full(&module("dissolvenza", SH_DIS), "fs_dis");
        let m_prog = module("programma", crate::programma::WGSL);
        let prg = crate::programma::Gpu::new(&device, full(&m_prog, "fs_prog"), full(&m_prog, "fs_misura"), full(&m_prog, "fs_grosso"), full(&m_prog, "fs_bianchi"));
        let p_blur = full(&module("blur", SH_BLUR), "fs_blur");
        let m_depth = module("profondita", SH_DEPTH);
        let p_depth = full(&m_depth, "fs_depth");
        let p_stereo = full(&m_depth, "fs_stereo");
        let out_shader = module("uscita", SH_OUT);
        let m_pts = module("particelle", SH_PTS);
        let m_nv = module("nv12", SH_NV12);
        let hnd_shader = module("punti", SH_HND);
        let nv = |fs: &str, fmt: wgpu::TextureFormat| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &m_nv, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &m_nv, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let p_y = nv("fs_y", wgpu::TextureFormat::R8Unorm);
        let p_uv = nv("fs_uv", wgpu::TextureFormat::Rg8Unorm);
        let p_rgb = nv("fs_rgb", FMT);
        let st_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rtx-stati"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::COMPUTE, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::COMPUTE, ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: FMT, view_dimension: wgpu::TextureViewDimension::D2 }, count: None },
            ],
        });
        let m_st = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("rtx-stati"), source: wgpu::ShaderSource::Wgsl(SH_RTX_STATES.into()) });
        let st_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&st_bgl)], immediate_size: 0 });
        let p_st = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("rtx-stati"), layout: Some(&st_pl), module: &m_st, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let vsr = crate::rtx::Vsr::start(&adapter.get_info(), &device);
        let p_pts = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particelle"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &m_pts,
                entry_point: Some("vs_pts"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x2] })],
            },
            fragment: Some(wgpu::FragmentState { module: &m_pts, entry_point: Some("fs_pts"), compilation_options: Default::default(), targets: &[Some(FMT.into())] }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let smp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let idx = mapping::indices();
        let ibuf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (idx.len() * 2) as u64, usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        queue.write_buffer(&ibuf, 0, bytemuck::cast_slice(&idx));
        let dummy = (mk_tex(&device, 1, 1, wgpu::TextureFormat::R8Unorm, false), mk_tex(&device, 1, 1, wgpu::TextureFormat::Rg8Unorm, false));
        let black = mk_tex(&device, 1, 1, FMT, false);
        queue.write_texture(black.tex.as_image_copy(), &[0, 0, 0, 255], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        let tes = crate::tessuto::Gpu::new(&device, FMT);
        let cde = crate::corde::Gpu::new(&device, FMT);
        let crs = crate::creste::Gpu::new(&device, FMT);
        let lava = crate::lava::Gpu::new(&device);
        let cel = crate::cellule::Gpu::new(&device);
        let tst = crate::testi::Gpu::new(&device);
        let vel = crate::veli::Gpu::new(&device);
        let cd2 = crate::corde2::Gpu::new(&device);
        let cr2 = crate::creste2::Gpu::new(&device);
        let ril = crate::rilievo::Gpu::new(&device);
        let lne = crate::linee::Gpu::new(&device);
        let rtt = crate::rette::Gpu::new(&device);
        let flu = crate::fluido::Gpu::new(&device);
        let dat = crate::dati::Gpu::new(&device);
        let prc = crate::processi::Gpu::new(&device);
        let gri = crate::griglie::Gpu::new(&device);
        let plx = crate::plexus::Gpu::new(&device);
        let wfr = crate::wireframe::Gpu::new(&device);
        let cri = crate::cristalli::Gpu::new(&device);
        let mic = crate::micelio::Gpu::new(&device);
        let tav = crate::tavole::Gpu::new(&device);
        let blb = crate::blob::Gpu::new(&device);
        let sp2 = crate::spectra2::Gpu::new(&device);
        let cpx = crate::creste::Px::new(&device, FMT);
        let m_crs = module("creste", &format!("{}{}", crate::creste::LUT_WGSL, crate::creste::FX_WGSL));
        let p_crs = full(&m_crs, "fs_crs");
        let timer = Timer::new(&device, &queue);
        Self {
            timer, misura: false, instance, adapter, device, queue, layout, pl, smp, p_ch, p_tx, p_bl, p_bl0, p_tr0, p_dis, sfuma: Vec::new(), libere: Vec::new(), p_tr, p_blur, p_depth, p_stereo, scratch: Vec::new(), small: Small::default(), alias: Vec::new(), opaque: Vec::new(), pv_drawn: Vec::new(), full_path: false, p_pts, p_y, p_uv, p_rgb, st_bgl, p_st, vsr, rtx: Vec::new(), fresh: Vec::new(), hnd_shader, p_hnd: HashMap::new(), rec: None, rec_ready: Vec::new(), rec_drops: 0, parts: HashMap::new(), tes, cde, crs, lava, cel, tst, vel, cd2, cr2, ril, lne, rtt, flu, dat, prc, gri, plx, wfr, cri, mic, tav, blb, sp2, cpx, p_crs, prg, canvas: Vec::new(), out_shader, p_out: HashMap::new(), usc: HashMap::new(), mascheraio: Mascheraio::new(), ibuf, icount: idx.len() as u32,
            dummy, black, nv12: Vec::new(), chan: Vec::new(), bus: Vec::new(), res: (0, 0), ubufs: Vec::new(), upos: 0, frame_no: 0, previews: HashMap::new(), pv_ready: Vec::new(), wins: Vec::new(), adapter_name, attesa: 0.0, invio: 0.0, init_ms: (dev_ms, t_pipe.elapsed().as_millis()),
        }
    }

    fn add_surface(&mut self, window: Arc<Window>, surface: wgpu::Surface<'static>, id: i64, mon: &str) {
        let size = window.inner_size();
        let sbordo = if window.current_monitor().is_some_and(|m| !window.is_decorated() && size.height == m.size().height + SBORDO) { SBORDO } else { 0 };
        // mai oltre il massimo della scheda: wgpu si ferma (msi, 28/12)
        let max = self.device.limits().max_texture_dimension_2d;
        let mut config = surface.get_default_config(&self.adapter, size.width.clamp(1, max), size.height.clamp(1, max)).expect("superficie non configurabile");
        // non sRGB: i valori sono gia' in gamma come nei canvas (vedi sopra)
        if let Some(f) = surface.get_capabilities(&self.adapter).formats.iter().find(|f| !f.is_srgb()) { config.format = *f; }
        config.present_mode = wgpu::PresentMode::Fifo;
        // tre in coda: con due, dopo un intoppo da anteprime 4K restava a ~51 fps (2 giri su 5, 28/12)
        // solo oltre 1080p: a 1080p due bastano, e il terzo costa 17 ms
        config.desired_maximum_frame_latency = if sbordo > 0 { 3 } else { 2 };
        surface.configure(&self.device, &config);
        self.wins.push(Win { id, mon: mon.to_string(), window, surface, config, sbordo });
    }

    pub fn add_window(&mut self, window: Arc<Window>, id: i64, mon: &str) -> anyhow::Result<()> {
        let surface = self.instance.create_surface(window.clone())?;
        self.add_surface(window, surface, id, mon);
        Ok(())
    }

    pub fn remove_window(&mut self, k: usize) { self.wins.remove(k); }

    /// misura di adesso, non quella dell'evento: puo' arrivare in ritardo, dopo una correzione
    pub fn resize(&mut self, wid: winit::window::WindowId) {
        let max = self.device.limits().max_texture_dimension_2d;
        if let Some(win) = self.wins.iter_mut().find(|x| x.window.id() == wid) {
            let z = win.window.inner_size();
            if z.width == 0 || z.height == 0 { return; }
            win.config.width = z.width.min(max);
            win.config.height = z.height.min(max);
            win.surface.configure(&self.device, &win.config);
        }
    }

    /// carica un frame NV12 nelle texture del canale `i`
    pub fn upload(&mut self, i: usize, f: &Frame) {
        while self.nv12.len() <= i { self.nv12.push(None); }
        if !matches!(&self.nv12[i], Some((_, _, w, h)) if *w == f.width && *h == f.height) {
            let ty = mk_tex(&self.device, f.width, f.height, wgpu::TextureFormat::R8Unorm, false);
            let tuv = mk_tex(&self.device, f.width.div_ceil(2), f.height.div_ceil(2), wgpu::TextureFormat::Rg8Unorm, false);
            self.nv12[i] = Some((ty, tuv, f.width, f.height));
        }
        let (ty, tuv, ..) = self.nv12[i].as_ref().unwrap();
        let put = |t: &wgpu::Texture, data: &[u8], stride: u32, w: u32, h: u32| {
            self.queue.write_texture(t.as_image_copy(), data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        };
        put(&ty.tex, f.y(), f.y_stride, f.width, f.height);
        put(&tuv.tex, f.uv(), f.uv_stride, f.width.div_ceil(2), f.height.div_ceil(2));
        while self.fresh.len() <= i { self.fresh.push(false); }
        self.fresh[i] = true;
    }

    /// upscaler NVIDIA: "attivo", "avvio", "assente" (None se la GPU non e' NVIDIA o manca l'SDK)
    pub fn rtx_status(&self) -> Option<&'static str> { self.vsr.as_ref().map(|v| v.status()) }

    /// canali passati davvero da NVIDIA nell'ultimo frame (oltre x4, sorgente non piu' piccola o
    /// NVIDIA assente: shader). Per la riga UPSCALE della Regia
    pub fn rtx_chans(&self) -> Vec<usize> {
        self.rtx.iter().enumerate().filter(|(_, r)| r.as_ref().is_some_and(|r| r.last == self.frame_no)).map(|(i, _)| i).collect()
    }

    /// righe dell'upscaler NVIDIA per motore.log
    pub fn take_msgs(&self) -> Vec<String> { self.vsr.as_ref().map(|v| v.take_msgs()).unwrap_or_default() }

    fn mk_rtx(&self, vw: u32, vh: u32, ow: u32, oh: u32) -> RtxCh {
        let rin = mk_tex(&self.device, vw, vh, FMT, true);
        let rout = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rtx-out"),
            size: wgpu::Extent3d { width: ow, height: oh, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FMT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        });
        let rview = rout.create_view(&Default::default());
        let states = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.st_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&rin.view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&rview) },
            ],
        });
        RtxCh { rin, rout, rview, states, src: (vw, vh), dst: (ow, oh), q: 0, last: 0 }
    }

    /// upscaler NVIDIA, prima del frame e in un invio a parte (NGX lavora sulla stessa coda).
    /// Per ogni canale video con l'upscaler acceso e la sorgente ingrandita: NV12 -> RGBA alla
    /// risoluzione della sorgente, poi NGX lo ingrandisce alla dimensione in cui viene disegnato.
    /// Rifa' il lavoro solo con un frame nuovo o se cambia qualcosa. Ritorna i canali serviti
    fn rtx_prepass(&mut self, sc: &Scene, w: u32, h: u32, ao: f32) -> Vec<bool> {
        let mut on = vec![false; self.nv12.len()];
        let fresh = std::mem::take(&mut self.fresh);
        if !self.vsr.as_ref().is_some_and(|v| v.ready()) { return on; }
        let u = self.ubuf(&[0.0; 4]);
        let mut pre = self.device.create_command_encoder(&Default::default());
        let mut jobs = Vec::new();
        for cd in &sc.chans {
            // solo video e dal vivo: sulle immagini ferme NVIDIA appiattisce il dettaglio (misurato
            // l'11/12/2026, docs/regia-standalone.md), resta lo shader
            if cd.gk != 0 || cd.up <= 0.0 || cd.still || cd.pv { continue; }
            let Some((vw, vh)) = self.nv12.get(cd.ch).and_then(|x| x.as_ref()).map(|x| (x.2, x.3)) else { continue };
            let s = fit_scale(ao, vw, vh, cd.fit, cd.crop);
            // l'upscaler ingrandisce il frame intero: con il ritaglio, quanto serve perche' la parte rimasta riempia
            let (cw, chh) = crop_wh(cd.crop);
            let (ow, oh) = ((w as f32 / (s[0] * cw)).round() as u32, (h as f32 / (s[1] * chh)).round() as u32);
            // solo se la sorgente viene ingrandita davvero, fino a 4 volte e a 8K
            if oh * 100 < vh * 105 || ow > vw * 4 || oh > vh * 4 || ow > 7680 || oh > 4320 { continue; }
            while self.rtx.len() <= cd.ch { self.rtx.push(None); }
            let q = crate::rtx::Vsr::quality(cd.up);
            let stale = match &self.rtx[cd.ch] {
                Some(r) if r.src == (vw, vh) && r.dst == (ow, oh) => r.q != q || r.last + 1 != self.frame_no || fresh.get(cd.ch).copied().unwrap_or(false),
                _ => {
                    self.rtx[cd.ch] = Some(self.mk_rtx(vw, vh, ow, oh));
                    true
                }
            };
            on[cd.ch] = true;
            let r = self.rtx[cd.ch].as_mut().unwrap();
            r.last = self.frame_no;
            if !stale { continue; }
            r.q = q;
            let r = self.rtx[cd.ch].as_ref().unwrap();
            let (ty, tuv, ..) = self.nv12[cd.ch].as_ref().unwrap();
            let bg = self.bind(&ty.view, &tuv.view, u);
            Self::pass(&mut pre, &r.rin.view, &self.p_rgb, Some(&bg));
            {
                let mut p = pre.begin_compute_pass(&Default::default());
                p.set_pipeline(&self.p_st);
                p.set_bind_group(0, &r.states, &[]);
                p.dispatch_workgroups(1, 1, 1);
            }
            jobs.push(cd.ch);
        }
        if jobs.is_empty() { return on; }
        self.queue.submit([pre.finish()]);
        let vsr = self.vsr.as_ref().unwrap();
        for ch in jobs {
            let r = self.rtx[ch].as_ref().unwrap();
            if !vsr.eval(&r.rin.tex, &r.rout, r.src.0, r.src.1, r.dst.0, r.dst.1, r.q) {
                on.iter_mut().for_each(|x| *x = false);
                break;
            }
        }
        on
    }

    /// immagine RGBA mandata dalla Regia per il canale `i` (testo)
    pub fn upload_canvas(&mut self, i: usize, w: u32, h: u32, rgba: &[u8]) {
        while self.canvas.len() <= i { self.canvas.push(None); }
        if !matches!(&self.canvas[i], Some((_, cw, ch)) if *cw == w && *ch == h) {
            self.canvas[i] = Some((mk_tex(&self.device, w, h, FMT, false), w, h));
        }
        let (t, ..) = self.canvas[i].as_ref().unwrap();
        self.queue.write_texture(t.tex.as_image_copy(), rgba, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
    }

    /// un passo delle particelle del canale: sposta i punti, sfuma la scia, disegna i punti
    fn step_particles(&mut self, enc: &mut wgpu::CommandEncoder, cd: &ChanDraw, w: u32, h: u32) {
        if self.parts.get(&cd.ch).is_none_or(|p| p.res != (w, h)) {
            let mut seed = 0x9E37_79B9u32 ^ (cd.ch as u32).wrapping_mul(7919);
            let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 };
            let pts: Vec<[f32; 2]> = (0..NPTS).map(|_| [rnd(), rnd()]).collect();
            let trail = [mk_tex(&self.device, w, h, FMT, true), mk_tex(&self.device, w, h, FMT, true)];
            Self::pass(enc, &trail[0].view, &self.p_bl, None);
            Self::pass(enc, &trail[1].view, &self.p_bl, None);
            let vbuf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (NPTS * 8) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            self.parts.insert(cd.ch, Parts { pts, trail, cur: 0, last_t: cd.t, vbuf, res: (w, h) });
        }
        let p = self.parts.get_mut(&cd.ch).unwrap();
        let dt = (cd.t - p.last_t).clamp(0.0, 0.1);
        p.last_t = cd.t;
        let t = cd.t;
        for q in p.pts.iter_mut() {
            let a = (q[0] * 7.0 + t * 0.5).sin() * 2.2 + (q[1] * 6.0 - t * 0.35).cos() * 2.2;
            q[0] = (q[0] + a.cos() * dt * 0.06 + 1.0) % 1.0;
            q[1] = (q[1] + a.sin() * dt * 0.06 + 1.0) % 1.0;
        }
        self.queue.write_buffer(&p.vbuf, 0, bytemuck::cast_slice(&p.pts));
        let cur = p.cur;
        // scia: il frame di prima con il 10% di nero sopra (fillStyle rgba(0,0,0,.1))
        let u = self.ubuf(&[0.0, 0.1, 0.0, 0.0]);
        let bg = self.bind(&self.parts[&cd.ch].trail[cur].view, &self.black.view, u);
        Self::pass(enc, &self.parts[&cd.ch].trail[1 - cur].view, &self.p_bl, Some(&bg));
        let col = hsl(cd.hue as f64, 0.9, 0.65);
        let sz = (2.5 * h as f32 / 720.0).max(1.5);
        let u = self.ubuf(&[col[0], col[1], col[2], 1.0, sz / w as f32, sz / h as f32, 0.0, 0.0]);
        let bg = self.bind(&self.dummy.0.view, &self.dummy.1.view, u);
        {
            let p = &self.parts[&cd.ch];
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &p.trail[1 - cur].view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            rp.set_pipeline(&self.p_pts);
            rp.set_bind_group(0, &bg, &[]);
            rp.set_vertex_buffer(0, p.vbuf.slice(..));
            rp.draw(0..4, 0..NPTS as u32);
        }
        self.parts.get_mut(&cd.ch).unwrap().cur = 1 - cur;
    }

    fn ubuf(&mut self, data: &[f32]) -> usize {
        if self.upos >= self.ubufs.len() {
            self.ubufs.push(self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        self.queue.write_buffer(&self.ubufs[self.upos], 0, bytemuck::cast_slice(data));
        self.upos += 1;
        self.upos - 1
    }

    fn bind(&self, a: &wgpu::TextureView, b: &wgpu::TextureView, u: usize) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.smp) },
                wgpu::BindGroupEntry { binding: 3, resource: self.ubufs[u].as_entire_binding() },
            ],
        })
    }

    fn pass(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: Option<&wgpu::BindGroup>) {
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        if let Some(bg) = bg {
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        }
    }

    fn hnd_pipeline(&mut self, fmt: wgpu::TextureFormat) {
        if self.p_hnd.contains_key(&fmt) { return; }
        let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("punti"),
            layout: Some(&self.pl),
            vertex: wgpu::VertexState {
                module: &self.hnd_shader,
                entry_point: Some("vs_h"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32] })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.hnd_shader,
                entry_point: Some("fs_h"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        self.p_hnd.insert(fmt, p);
    }

    fn out_pipeline(&mut self, fmt: wgpu::TextureFormat) {
        if self.p_out.contains_key(&fmt) { return; }
        let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("uscita"),
            layout: Some(&self.pl),
            vertex: wgpu::VertexState {
                module: &self.out_shader,
                entry_point: Some("vs_out"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2],
                })],
            },
            fragment: Some(wgpu::FragmentState { module: &self.out_shader, entry_point: Some("fs_out"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        self.p_out.insert(fmt, p);
    }

    /// maschere arrivate dal filo che le disegna: sulla scheda video
    fn maschere_pronte(&mut self) {
        while let Ok((id, (w, h), px)) = self.mascheraio.pronte.try_recv() {
            let Some(g) = self.usc.get_mut(&id) else { continue };
            if g.chiesta.is_none() { continue; } // tolte nel frattempo
            if g.mk.as_ref().is_none_or(|t| (t.tex.width(), t.tex.height()) != (w, h)) {
                g.mk = Some(mk_tex(&self.device, w, h, wgpu::TextureFormat::R8Unorm, false));
            }
            self.queue.write_texture(g.mk.as_ref().unwrap().tex.as_image_copy(), &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        }
    }

    /// cosa disegnare per un'uscita `w` x `h`: slice principale e slice accese (dal basso), ognuna con
    /// i suoi dati e la sua maglia. `mis` = misura per la maschera, `griglia` = col mapping (tasto G)
    fn parti_uscita(&mut self, o: &OutCfg, (w, h): (u32, u32), mis: (u32, u32), nero: bool, griglia: bool, fin: (Src, Src, Src)) -> Vec<(wgpu::BindGroup, wgpu::Buffer)> {
        let mut g = self.usc.remove(&o.id).unwrap_or_default();
        let vuole = o.mk.iter().any(|m| m.on);
        if !vuole {
            (g.mk, g.chiesta) = (None, None);
        } else if g.chiesta.as_ref().is_none_or(|c| c.0 != mis || c.1 != o.mk) {
            let k = (mis, o.mk.clone());
            let _ = self.mascheraio.chiedi.send((o.id, k.clone()));
            g.chiesta = Some(k);
        }
        // la prima maschera non e' ancora pronta: l'uscita resta com'era (mai un lampo senza maschera);
        // se non si e' mai vista, nero
        let manca = vuole && g.mk.is_none();
        let cfg = match &g.vista {
            Some(v) if manca => v.clone(),
            _ => o.clone(),
        };
        let nero = nero || (manca && g.vista.is_none());
        let (mut out, mut dati) = (Vec::new(), Vec::new());
        for (n, (i, crop, fe, map, _)) in cfg.parti().into_iter().enumerate() {
            if g.maglie.get(n).is_none_or(|m| m.0 != *map) {
                let v = map.mesh();
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (v.len() * 4) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                self.queue.write_buffer(&buf, 0, bytemuck::cast_slice(&v));
                if n < g.maglie.len() { g.maglie[n] = (map.clone(), buf); } else { g.maglie.push((map.clone(), buf)); }
            }
            let scelta = !cfg.el.0 && cfg.el.1 == i;
            dati.push((n, [crop[0], crop[1], crop[2], crop[3], fe[0], fe[1], fe[2], fe[3],
                       if cfg.mirror { 1.0 } else { 0.0 }, cfg.bri, if nero { 1.0 } else { 0.0 }, if griglia && cfg.show && scelta { 1.0 } else { 0.0 },
                       w as f32, h as f32, cfg.con, if g.mk.is_some() { 1.0 } else { 0.0 }]));
        }
        for (n, d) in dati {
            let u = self.ubuf(&d);
            let bg = self.bind(self.view(Self::src_of(&cfg.src, fin.0, fin.1, fin.2)), g.mk.as_ref().map_or(&self.dummy.1.view, |t| &t.view), u);
            out.push((bg, g.maglie[n].1.clone()));
        }
        if !manca { g.vista = Some(cfg); }
        self.usc.insert(o.id, g);
        out
    }

    /// punti dell'elemento nell'editor: (x, y, tipo) come li vuole lo shader dei punti
    fn punti_uscita(o: &OutCfg) -> Vec<f32> {
        let mut v = Vec::new();
        if !o.el.0 {
            let (map, mesh) = match o.slice.get(o.el.1.max(-1) as usize) {
                Some(s) if o.el.1 >= 0 => (&s.map, s.mesh),
                _ => (&o.map, o.mesh),
            };
            for (i, p) in map.handles(mesh).iter().enumerate() { v.extend([p[0] as f32, p[1] as f32, if i == o.sel { 1.0 } else { 0.0 }]); }
            return v;
        }
        let Some(m) = o.mk.get(o.el.1.max(0) as usize) else { return v };
        let c = m.contorno(24);
        for k in 0..c.len() {
            let (a, b) = (c[k], c[(k + 1) % c.len()]);
            let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.008).ceil().clamp(1.0, 125.0) as usize;
            for s in 0..n {
                let t = s as f64 / n as f64;
                v.extend([(a[0] + (b[0] - a[0]) * t) as f32, (a[1] + (b[1] - a[1]) * t) as f32, 4.0]);
            }
        }
        for (k, n) in m.nodi.iter().enumerate() {
            for q in [n.i, n.o] { if q != n.p { v.extend([q[0] as f32, q[1] as f32, 5.0]); } }
            v.extend([n.p[0] as f32, n.p[1] as f32, if k == o.sel / 3 { 3.0 } else { 2.0 }]);
        }
        v
    }

    /// disegna la scena in tutte le finestre e le presenta al prossimo refresh.
    /// `outs`: uscite della Regia (vuoto = una sola uscita col programma, senza mapping)
    /// anteprime rilette dalla GPU dall'ultima chiamata: (chiave, larghezza, altezza, RGBA)
    /// ms medi della scheda video per tappa dall'ultima richiesta: generatori, canali, mix, anteprime, uscite
    pub fn take_gpu_ms(&mut self) -> Option<[f64; TAPPE]> {
        let t = self.timer.as_mut()?;
        if t.n == 0 { return None; }
        let r = t.sum.map(|x| x / t.n as f64);
        (t.sum, t.n) = ([0.0; TAPPE], 0);
        Some(r)
    }

    /// come sopra, per la Protezione fps: ms in tutto e per canale con un Tessuto (se `misura`)
    pub fn take_prot_ms(&mut self) -> Option<(f64, std::collections::HashMap<usize, f64>)> {
        let t = self.timer.as_mut()?;
        let (s, n) = (std::mem::take(&mut t.ps), std::mem::take(&mut t.pn));
        let pc = std::mem::take(&mut t.pc);
        if n == 0 { return None; }
        Some((s / n as f64, pc.into_iter().map(|(ch, (s, n))| (ch, s / n.max(1) as f64)).collect()))
    }

    pub fn take_previews(&mut self) -> Vec<(String, u32, u32, Vec<u8>)> { std::mem::take(&mut self.pv_ready) }

    /// frame registrati riletti dalla GPU: (NV12 w*h*3/2, pts), in ordine di tempo
    pub fn take_rec(&mut self) -> Vec<(Vec<u8>, f64)> {
        let mut v = std::mem::take(&mut self.rec_ready);
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    }

    /// una sorgente per nome: pgm, A, B, c<n> (canale), altrimenti il programma
    fn src_of(src: &str, a_fin: Src, b_fin: Src, p_fin: Src) -> Src {
        match src {
            "A" => a_fin,
            "B" => b_fin,
            s if s.starts_with('c') => s[1..].parse::<usize>().map(Src::Chan).unwrap_or(Src::Nero),
            _ => p_fin,
        }
    }

    /// raccoglie le anteprime gia' copiate (lettura asincrona: non aspetta mai la GPU)
    fn collect_previews(&mut self) {
        let _ = self.device.poll(wgpu::PollType::Poll);
        if let Some(t) = self.timer.as_mut() { t.collect(); }
        for (k, pv) in self.previews.iter() {
            if pv.state.load(Ordering::Acquire) != 2 { continue; }
            if let Ok(view) = pv.buf.get_mapped_range(..) {
                let mut rgba = Vec::with_capacity((pv.w * pv.h * 4) as usize);
                for row in 0..pv.h as usize { rgba.extend_from_slice(&view[row * pv.bpr as usize..row * pv.bpr as usize + pv.w as usize * 4]); }
                drop(view);
                self.pv_ready.push((k.clone(), pv.w, pv.h, rgba));
            }
            pv.buf.unmap();
            pv.state.store(0, Ordering::Release);
        }
        if let Some(r) = &self.rec {
            for (buf, st, pts) in &r.slots {
                if st.load(Ordering::Acquire) != 2 { continue; }
                if let Ok(view) = buf.get_mapped_range(..) {
                    let (w, h) = (r.w as usize, r.h as usize);
                    let mut nv = Vec::with_capacity(w * h * 3 / 2);
                    for row in 0..h { let o = row * r.ybpr as usize; nv.extend_from_slice(&view[o..o + w]); }
                    let base = r.ybpr as usize * h;
                    for row in 0..h / 2 { let o = base + row * r.uvbpr as usize; nv.extend_from_slice(&view[o..o + w]); }
                    drop(view);
                    self.rec_ready.push((nv, *pts));
                }
                buf.unmap();
                st.store(0, Ordering::Release);
            }
        }
    }

    pub fn render(&mut self, sc: &Scene, outs: &[OutCfg], pv_want: &[(String, u32)], rec: Option<&RecReq>) -> bool {
        (self.attesa, self.invio) = (0.0, 0.0);
        self.collect_previews();
        self.upos = 0;
        self.tes.begin();
        self.lava.begin();
        self.cel.begin();
        self.tst.begin();
        self.vel.begin();
        self.cd2.begin();
        self.cr2.begin();
        self.ril.begin();
        self.lne.begin();
        self.rtt.begin();
        self.flu.begin();
        self.dat.begin();
        self.prc.begin();
        self.gri.begin();
        self.plx.begin();
        self.wfr.begin();
        self.cri.begin();
        self.mic.begin();
        self.tav.begin();
        self.blb.begin();
        self.sp2.begin();
        self.frame_no += 1;
        let (w, h) = sc.res;
        if self.res != (w, h) {
            self.res = (w, h);
            self.bus = (0..6).map(|_| mk_tex(&self.device, w, h, FMT, true)).collect();
            self.chan.clear();
            self.alias.clear();
            self.opaque.clear();
            self.pv_drawn.clear();
            self.sfuma.clear();
            self.libere.clear();
            self.small = Small { res: small_res(w, h), ..Default::default() };
            self.scratch = (0..5).map(|_| mk_tex(&self.device, w, h, FMT, true)).collect();
        }
        let ao = w as f32 / h.max(1) as f32;
        let rtx_on = self.rtx_prepass(sc, w, h, ao);
        let mut enc = self.device.create_command_encoder(&Default::default());

        // tempi della scheda video: solo se c'e' un buffer libero da leggere
        let tslot = self.timer.as_ref().and_then(|t| t.rd.iter().position(|r| r.1.load(Ordering::Acquire) == 0));
        macro_rules! tappa { ($k:expr) => { if let (Some(_), Some(t)) = (tslot, &self.timer) { enc.write_timestamp(&t.qs, $k); } } }
        tappa!(0);
        // Protezione fps accesa: anche il tempo di ogni Tessuto
        let mut chi: Vec<usize> = Vec::new();
        macro_rules! prova { ($ch:expr, $fine:expr) => { if self.misura && chi.len() < PROVE {
            tappa!((TAPPE + 1 + chi.len() * 2) as u32 + $fine);
            if $fine == 1 { chi.push($ch); }
        } } }

        self.foto_dissolvenze(&mut enc, sc);
        // generatori: ognuno nella sua texture
        for cd in &sc.chans {
            // solo per l'anteprima: piccolo (le Creste no: a misura nuova rifanno il calcolo del campo)
            let (gw, gh) = if cd.pv { self.small.res } else if cd.lite > 0 { crate::tessuto::light_res((w, h), crate::protezione::righe(cd.lite)) } else { (w, h) };
            let tes = cd.gk != crate::engine::GK_BLOB && cd.righe().is_some();
            if tes { prova!(cd.ch, 0); }
            if cd.gk == 11 { self.step_particles(&mut enc, cd, w, h); }
            if cd.gk == crate::engine::GK_TESSUTO { self.tes.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.tes, &cd.ear, cd.t, cd.hue, (gw, gh), cd.pv); }
            if cd.gk == crate::engine::GK_CORDE { self.cde.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.cde, cd.cear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_LAVA { self.lava.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.lava, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_TESTI { self.tst.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.tst, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_VELI { self.vel.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.vel, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_LINEE { self.lne.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.lne, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_RETTE { self.rtt.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.rtt, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_FLUIDO { self.flu.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.flu, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_DATI { self.dat.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.dat, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_PROCESSI { self.prc.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.prc, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_GRIGLIE { self.gri.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.gri, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_PLEXUS { self.plx.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.plx, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_WIREFRAME { self.wfr.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.wfr, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_CRISTALLI { self.cri.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.cri, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_MICELIO { self.mic.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.mic, &cd.ear, cd.t, (gw, gh), cd.lite > 0); }
            if cd.gk == crate::engine::GK_TAVOLE { self.tav.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.tav, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_SPECTRA2 { self.sp2.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.sp2, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_RILIEVO { self.ril.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.ril, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_CRESTE2 { self.cr2.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.cr2, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_CORDE2 { self.cd2.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.cd2, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_CELLULE { self.cel.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.cel, &cd.ear, cd.t, (gw, gh)); }
            if cd.gk == crate::engine::GK_CRESTE { self.crs.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.crs, cd.t, (w, h)); }
            if tes { prova!(cd.ch, 1); }
        }
        tappa!(1);

        // canali; i Blob per ultimi, perche' guardano gli altri
        let blob = |cd: &&ChanDraw| cd.gk == crate::engine::GK_BLOB;
        for cd in sc.chans.iter().filter(|c| !blob(c)).chain(sc.chans.iter().filter(blob)) {
            if blob(&cd) {
                let sorg = self.guardata(&mut enc, sc, cd);
                prova!(cd.ch, 0);
                self.blb.frame(&self.device, &self.queue, &mut enc, cd.ch, &cd.blb, &cd.ear, cd.t, if cd.pv { self.small.res } else if cd.lite > 0 { crate::tessuto::light_res((w, h), crate::protezione::righe(cd.lite)) } else { (w, h) }, &sorg);
                prova!(cd.ch, 1);
            }
            while self.chan.len() <= cd.ch { self.chan.push(None); }
            while self.small.chan.len() <= cd.ch { self.small.chan.push(None); }
            while self.alias.len() <= cd.ch { self.alias.push(None); self.opaque.push(false); self.pv_drawn.push(false); }
            let fx = cd.fx;
            let own = match cd.gk {
                crate::engine::GK_TESSUTO => self.tes.out(cd.ch),
                crate::engine::GK_CORDE => self.cde.out(cd.ch),
                crate::engine::GK_LAVA => self.lava.out(cd.ch),
                crate::engine::GK_CELLULE => self.cel.out(cd.ch),
                crate::engine::GK_TESTI => self.tst.out(cd.ch),
                crate::engine::GK_VELI => self.vel.out(cd.ch),
                crate::engine::GK_CORDE2 => self.cd2.out(cd.ch),
                crate::engine::GK_CRESTE2 => self.cr2.out(cd.ch),
                crate::engine::GK_RILIEVO => self.ril.out(cd.ch),
                crate::engine::GK_LINEE => self.lne.out(cd.ch),
                crate::engine::GK_RETTE => self.rtt.out(cd.ch),
                crate::engine::GK_FLUIDO => self.flu.out(cd.ch),
                crate::engine::GK_DATI => self.dat.out(cd.ch),
                crate::engine::GK_PROCESSI => self.prc.out(cd.ch),
                crate::engine::GK_GRIGLIE => self.gri.out(cd.ch),
                crate::engine::GK_PLEXUS => self.plx.out(cd.ch),
                crate::engine::GK_WIREFRAME => self.wfr.out(cd.ch),
                crate::engine::GK_CRISTALLI => self.cri.out(cd.ch),
                crate::engine::GK_MICELIO => self.mic.out(cd.ch),
                crate::engine::GK_TAVOLE => self.tav.out(cd.ch),
                crate::engine::GK_BLOB => self.blb.out(cd.ch),
                crate::engine::GK_SPECTRA2 => self.sp2.out(cd.ch),
                crate::engine::GK_CRESTE => self.crs.out(cd.ch),
                _ => None,
            }.cloned();
            let crest = cd.crs.fx > 0.5 && cd.gk != crate::engine::GK_CRESTE;
            let parts = cd.crs.px > 0.5;
            let passes = crest || parts || fx.blur > 0.01 || fx.depth > 0.002 || fx.stereo > 0.002;
            // copre tutto il quadro: nessun bordo trasparente (zoom, rotazione, strappi) e nessuna alfa propria
            let covers = fx.zoom >= 1.0 && fx.rot == 0.0 && fx.deform < 0.002 && fx.noise < 0.002 && cd.gk != 12 && !passes;
            let plain = covers && fx.zoom == 1.0 && fx.fhue.abs() <= 0.01 && fx.inv == 0.0 && fx.bri == 100.0 && fx.con == 100.0 && fx.sat == 100.0;
            self.opaque[cd.ch] = covers && !self.full_path;
            self.pv_drawn[cd.ch] = cd.pv;
            self.alias[cd.ch] = if plain && !self.full_path { own.clone() } else { None };
            if self.alias[cd.ch].is_some() { self.dissolvi(&mut enc, cd); continue; }
            let (w, h) = if cd.pv { self.small.res } else { (w, h) };
            {
                let t = if cd.pv { &mut self.small.chan[cd.ch] } else { &mut self.chan[cd.ch] };
                if t.is_none() { *t = Some(mk_tex(&self.device, w, h, FMT, true)); }
            }
            if cd.pv && self.small.scratch.is_empty() { self.small.scratch = (0..5).map(|_| mk_tex(&self.device, w, h, FMT, true)).collect(); }
            let (vw, vh) = self.nv12.get(cd.ch).and_then(|x| x.as_ref()).map(|x| (x.2, x.3)).unwrap_or((w, h));
            let scale = fit_scale(ao, vw, vh, cd.fit, cd.crop);
            let (cw, chh) = crop_wh(cd.crop);
            let rtx = cd.gk == 0 && !cd.pv && rtx_on.get(cd.ch).copied().unwrap_or(false);
            let data = [
                cd.gk as f32, cd.t, cd.hue, ao,
                scale[0], scale[1], fx.zoom, fx.rot.to_radians(),
                fx.deform, fx.dfreq, fx.noise, (self.frame_no % 997) as f32,
                fx.fhue, fx.inv, fx.bri, fx.con,
                fx.sat, fx.blur, h as f32, if rtx { -1.0 } else if cd.gk == 0 && cd.up > 0.0 { 1.0 + cd.up } else { 0.0 },
                cd.color[0], cd.color[1], cd.color[2], 1.0,
                cd.crop[0], cd.crop[1], cw, chh,
            ];
            let u = self.ubuf(&data);
            let (a, b) = match (cd.gk, self.nv12.get(cd.ch).and_then(|x| x.as_ref())) {
                (0, Some(_)) if rtx => (&self.rtx[cd.ch].as_ref().unwrap().rview, &self.dummy.1.view),
                (0, Some((ty, tuv, ..))) => (&ty.view, &tuv.view),
                (11, _) => { let p = &self.parts[&cd.ch]; (&p.trail[p.cur].view, &self.dummy.1.view) }
                // tutti i generatori con la loro texture, anche quelli che verranno
                (crate::engine::GK_TESSUTO.., _) => (own.as_ref().unwrap_or(&self.black.view), &self.dummy.1.view),
                (12, _) => match self.canvas.get(cd.ch).and_then(|x| x.as_ref()) {
                    Some((t, ..)) => (&t.view, &self.dummy.1.view),
                    None => (&self.black.view, &self.dummy.1.view),
                },
                _ => (&self.dummy.0.view, &self.dummy.1.view),
            };
            let bg = self.bind(a, b, u);
            // passaggi in fila: canale -> creste -> particelle -> blur -> profondita' -> stereo; ognuno scrive in una
            // texture d'appoggio (0, 1, 2, 0), l'ultimo in quella del canale
            if parts {
                let seed = if cd.gk == crate::engine::GK_CRESTE { self.crs.seed_now(cd.ch).unwrap_or(cd.crs.seed) } else { cd.crs.seed };
                self.cpx.prepare(&self.device, &self.queue, cd.ch, &cd.crs, seed, cd.t, (w, h));
            }
            let (blur, depth, stereo) = (fx.blur > 0.01, fx.depth > 0.002, fx.stereo > 0.002);
            let n = crest as usize + parts as usize + blur as usize + depth as usize + stereo as usize;
            let out = |k: usize| if k == n { None } else { Some(k) };
            // uniform prima (ubuf vuole &mut self), poi i passaggi leggono solo
            let ub_blur = if blur { Some(self.ubuf(&[fx.blur / (h as f32 * ao), fx.blur / h as f32, 0.0, 0.0])) } else { None };
            let ud = [fx.depth, fx.dsty, ao, cd.t, 1.0 / w as f32, 1.0 / h as f32, fx.stereo, fx.smode];
            let ub_d = if depth || stereo { Some(self.ubuf(&ud)) } else { None };
            let ub_c = if crest { Some(self.ubuf(&cd.crs.fx_uniform(cd.t))) } else { None };
            let s = &*self;
            let view = |t: Option<usize>| match t { Some(k) => if cd.pv { &s.small.scratch[k].view } else { &s.scratch[k].view }, None => if cd.pv { &s.small.chan[cd.ch].as_ref().unwrap().view } else { &s.chan[cd.ch].as_ref().unwrap().view } };
            let mut k = 0;
            let mut cur = out(0);
            Self::pass(&mut enc, view(cur), if cd.gk >= 11 && !s.full_path { &s.p_tx } else { &s.p_ch }, Some(&bg));
            if let Some(ub) = ub_c {
                k += 1;
                let bgb = s.bind(view(cur), &s.dummy.1.view, ub);
                cur = out(k);
                Self::pass(&mut enc, view(cur), &s.p_crs, Some(&bgb));
            }
            if parts {
                k += 1;
                let from = cur;
                cur = out(k);
                s.cpx.draw(&s.device, &mut enc, cd.ch, view(from), view(cur));
            }
            if let Some(ub) = ub_blur {
                k += 1;
                let bgb = s.bind(view(cur), &s.dummy.1.view, ub);
                cur = out(k);
                Self::pass(&mut enc, view(cur), &s.p_blur, Some(&bgb));
            }
            let base = cur;
            if depth {
                k += 1;
                let bgb = s.bind(view(cur), &s.dummy.1.view, ub_d.unwrap());
                cur = out(k);
                Self::pass(&mut enc, view(cur), &s.p_depth, Some(&bgb));
            }
            if stereo {
                k += 1;
                let bgb = s.bind(view(cur), view(base), ub_d.unwrap());
                cur = out(k);
                Self::pass(&mut enc, view(cur), &s.p_stereo, Some(&bgb));
            }
            debug_assert!(cur.is_none());
            self.dissolvi(&mut enc, cd);
        }

        tappa!(2);
        // bus A e B, poi programma
        if (sc.small[0] || sc.small[1]) && self.small.bus.is_empty() {
            let (sw, sh) = self.small.res;
            self.small.bus = (0..4).map(|_| mk_tex(&self.device, sw, sh, FMT, true)).collect();
        }
        let a_fin = self.compose(&mut enc, sc, 0, if sc.small[0] { Src::Small(0) } else { Src::Bus(0) }, Src::Nero);
        let b_fin = self.compose(&mut enc, sc, 1, if sc.small[1] { Src::Small(2) } else { Src::Bus(2) }, Src::Nero);
        // crossfader tutto da una parte: il programma e' quel bus, senza passaggi
        let p0 = if sc.xf <= 0.0 && !self.full_path { a_fin } else if sc.xf >= 1.0 && !self.full_path { b_fin } else {
            let u = self.ubuf(&[sc.xf, sc.trans as f32, sc.tblend as f32, ao]);
            let bg = self.bind(self.view(a_fin), self.view(b_fin), u);
            Self::pass(&mut enc, &self.bus[4].view, if sc.trans == 0 && !self.full_path { &self.p_tr0 } else { &self.p_tr }, Some(&bg));
            Src::Bus(4)
        };
        let mut p_fin = self.compose(&mut enc, sc, 2, Src::Bus(4), p0);
        // effetti sul programma: un passaggio solo, prima del master come nella pagina
        if (sc.prog.acceso() || sc.prog.wht > 0.0) && !sc.blackout {
            self.prg.prepara(&self.queue, &sc.prog);
            if sc.prog.acceso() {
            let u = self.ubuf(&self.prg.uniform(&sc.prog, ao));
            let bg = self.bind(self.view(p_fin), &self.prg.lut_v, u);
            let dst = if p_fin == Src::Bus(4) { 5 } else { 4 };
            Self::pass(&mut enc, &self.bus[dst].view, &self.prg.p_prog, Some(&bg));
            p_fin = Src::Bus(dst);
            }
            // bianchi in colore: senza bianco nel quadro si fa solo la misura, ogni tanto
            if self.prg.riduci(&sc.prog) {
                let u = self.ubuf(&[0.0; 12]);
                let bg = self.bind(self.view(p_fin), &self.dummy.1.view, u);
                Self::pass(&mut enc, &self.prg.grosso_v, &self.prg.p_grosso, Some(&bg));
                self.prg.copia_grosso(&mut enc);
            }
            if self.prg.bianchi(&sc.prog) {
                let u = self.ubuf(&self.prg.uniform_bianchi(&sc.prog, ao));
                let bg = self.bind(self.view(p_fin), &self.prg.grosso_v, u);
                let dst = if p_fin == Src::Bus(4) { 5 } else { 4 };
                Self::pass(&mut enc, &self.bus[dst].view, &self.prg.p_bianchi, Some(&bg));
                p_fin = Src::Bus(dst);
            }
            if self.prg.misura(&sc.prog) {
                let u = self.ubuf(&[self.prg.guad, 0.0, 0.0, 0.0]);
                let bg = self.bind(self.view(p_fin), &self.dummy.1.view, u);
                Self::pass(&mut enc, &self.prg.mis_v, &self.prg.p_mis, Some(&bg));
                self.prg.copia(&mut enc);
            }
        } else { self.prg.guad = 1.0; }
        if sc.master < 0.999 {
            let u = self.ubuf(&[0.0, 1.0 - sc.master, 0.0, 0.0]);
            let bg = self.bind(self.view(p_fin), &self.black.view, u);
            let dst = if p_fin == Src::Bus(4) { 5 } else { 4 };
            Self::pass(&mut enc, &self.bus[dst].view, &self.p_bl0, Some(&bg));
            p_fin = Src::Bus(dst);
        }

        tappa!(3);
        // anteprime: ridotte sulla GPU e copiate in un buffer, rilette ai frame dopo
        let mut copied = Vec::new();
        for (key, pw) in pv_want {
            let chan = key.strip_prefix('c').and_then(|n| n.parse::<usize>().ok());
            let src = match key.as_str() { "pgm" | "A" | "B" => Self::src_of(key, a_fin, b_fin, p_fin), _ => Src::Chan(chan.unwrap_or(usize::MAX)) };
            if let Src::Chan(n) = src { if self.chan_view(n).is_none() { continue; } }
            let pw = (*pw).clamp(64, 1280);
            let ph = ((pw as f32 * h as f32 / w.max(1) as f32).round() as u32).max(2) & !1;
            if self.previews.get(key).is_none_or(|p| p.w != pw || p.h != ph) {
                let bpr = (pw * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
                let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FMT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let view = tex.create_view(&Default::default());
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * ph) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                if let Some(old) = self.previews.get(key) { if old.state.load(Ordering::Acquire) != 0 { continue; } }
                self.previews.insert(key.clone(), Pv { tex: Tex { tex, view }, buf, w: pw, h: ph, bpr, state: Arc::new(AtomicU8::new(0)) });
            }
            if self.previews[key].state.load(Ordering::Acquire) != 0 { continue; } // la lettura di prima non e' finita
            let u = self.ubuf(&[0.0, 1.0, self.solid(src), 0.0]);
            let bg = self.bind(&self.black.view, self.view(src), u);
            let pv = &self.previews[key];
            Self::pass(&mut enc, &pv.tex.view, &self.p_bl, Some(&bg));
            enc.copy_texture_to_buffer(pv.tex.tex.as_image_copy(),
                wgpu::TexelCopyBufferInfo { buffer: &pv.buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(pv.bpr), rows_per_image: Some(pv.h) } },
                wgpu::Extent3d { width: pv.w, height: pv.h, depth_or_array_layers: 1 });
            copied.push(key.clone());
        }

        let default_out = OutCfg::default();
        self.maschere_pronte();
        self.usc.retain(|id, _| *id == 0 || outs.iter().any(|o| o.id == *id));

        // registrazione: sorgente alla risoluzione del file -> NV12 sulla GPU -> copia in un buffer
        // libero (3 al massimo, letti ai frame dopo). Nessun buffer libero: il frame si perde.
        let mut rec_slot = None;
        if let Some(rq) = rec {
            let (rw, rh) = (rq.w.max(2) & !1, rq.h.max(2) & !1);
            if self.rec.as_ref().is_none_or(|r| r.w != rw || r.h != rh) {
                let cp = |w: u32, h: u32, fmt| {
                    let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                        label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
                        dimension: wgpu::TextureDimension::D2, format: fmt, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
                    });
                    let view = tex.create_view(&Default::default());
                    Tex { tex, view }
                };
                let al = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
                self.rec = Some(RecGpu { w: rw, h: rh, src: mk_tex(&self.device, rw, rh, FMT, true), y: cp(rw, rh, wgpu::TextureFormat::R8Unorm),
                    uv: cp(rw / 2, rh / 2, wgpu::TextureFormat::Rg8Unorm), ybpr: rw.div_ceil(al) * al, uvbpr: rw.div_ceil(al) * al, slots: Vec::new() });
            }
            let r = self.rec.as_mut().unwrap();
            let size = (r.ybpr * r.h + r.uvbpr * (r.h / 2)) as u64;
            let k = match r.slots.iter().position(|s| s.1.load(Ordering::Acquire) == 0) {
                Some(k) => Some(k),
                None if r.slots.len() < 3 => {
                    let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                    r.slots.push((buf, Arc::new(AtomicU8::new(0)), 0.0));
                    Some(r.slots.len() - 1)
                }
                None => None,
            };
            match k {
                None => self.rec_drops += 1,
                Some(k) => {
                    if let Some(id) = rq.src.strip_prefix('o').and_then(|n| n.parse::<i64>().ok()) {
                        // un'uscita come esce: ritaglio, bordi, specchio, luminosita' e mapping
                        let o = outs.iter().find(|o| o.id == id).cloned().unwrap_or_else(|| default_out.clone());
                        self.out_pipeline(FMT);
                        // la maschera ha la misura della finestra, se c'e' (la stessa texture per tutte e due)
                        let mis = self.wins.iter().find(|w| w.id == o.id).map_or((rw, rh), |w| w.size());
                        let parti = self.parti_uscita(&o, (rw, rh), gaia_link::maschere::misura(mis.0, mis.1), sc.blackout, false, (a_fin, b_fin, p_fin)); // senza griglia
                        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: None,
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &self.rec.as_ref().unwrap().src.view, resolve_target: None, depth_slice: None,
                                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                            })],
                            ..Default::default()
                        });
                        p.set_pipeline(&self.p_out[&FMT]);
                        p.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint16);
                        for (bg, vb) in &parti {
                            p.set_bind_group(0, bg, &[]);
                            p.set_vertex_buffer(0, vb.slice(..));
                            p.draw_indexed(0..self.icount, 0, 0..1);
                        }
                    } else {
                        let sv = Self::src_of(&rq.src, a_fin, b_fin, p_fin);
                        let u = self.ubuf(&[0.0, 1.0, self.solid(sv), 0.0]);
                        let bg = self.bind(&self.black.view, self.view(sv), u);
                        Self::pass(&mut enc, &self.rec.as_ref().unwrap().src.view, &self.p_bl, Some(&bg));
                    }
                    let u = self.ubuf(&[0.0; 4]);
                    let r = self.rec.as_ref().unwrap();
                    let bg = self.bind(&r.src.view, &self.dummy.1.view, u);
                    Self::pass(&mut enc, &r.y.view, &self.p_y, Some(&bg));
                    Self::pass(&mut enc, &r.uv.view, &self.p_uv, Some(&bg));
                    let buf = &r.slots[k].0;
                    enc.copy_texture_to_buffer(r.y.tex.as_image_copy(),
                        wgpu::TexelCopyBufferInfo { buffer: buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(r.ybpr), rows_per_image: Some(r.h) } },
                        wgpu::Extent3d { width: r.w, height: r.h, depth_or_array_layers: 1 });
                    enc.copy_texture_to_buffer(r.uv.tex.as_image_copy(),
                        wgpu::TexelCopyBufferInfo { buffer: buf, layout: wgpu::TexelCopyBufferLayout { offset: (r.ybpr * r.h) as u64, bytes_per_row: Some(r.uvbpr), rows_per_image: Some(r.h / 2) } },
                        wgpu::Extent3d { width: r.w / 2, height: r.h / 2, depth_or_array_layers: 1 });
                    self.rec.as_mut().unwrap().slots[k].2 = rq.pts;
                    rec_slot = Some(k);
                }
            }
        }

        tappa!(4);
        // uscite
        let mut frames = Vec::new();
        for k in 0..self.wins.len() {
            let o = outs.iter().find(|o| o.id == self.wins[k].id).unwrap_or(&default_out).clone();
            let fmt = self.wins[k].config.format;
            self.out_pipeline(fmt);
            let t0 = std::time::Instant::now();
            let preso = self.wins[k].surface.get_current_texture();
            self.attesa += t0.elapsed().as_secs_f64();
            let frame = match preso {
                wgpu::CurrentSurfaceTexture::Success(f) => f,
                wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                    self.wins[k].surface.configure(&self.device, &self.wins[k].config);
                    f
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => continue,
                _ => {
                    self.wins[k].surface.configure(&self.device, &self.wins[k].config);
                    continue;
                }
            };
            let mis = self.wins[k].size();
            let parti = self.parti_uscita(&o, mis, gaia_link::maschere::misura(mis.0, mis.1), sc.blackout, true, (a_fin, b_fin, p_fin));
            // punti da regolare (solo con la griglia accesa)
            let hnd = if o.show {
                self.hnd_pipeline(fmt);
                let (ww, wh) = self.wins[k].size();
                let inst = Self::punti_uscita(&o);
                let vb = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (inst.len() * 4).max(12) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                self.queue.write_buffer(&vb, 0, bytemuck::cast_slice(&inst));
                let hu = self.ubuf(&[ww as f32, wh as f32, 6.0 * (wh as f32 / 1080.0).max(1.0), 0.0]);
                Some((vb, (inst.len() / 3) as u32, hu))
            } else { None };
            let hbg = hnd.as_ref().map(|h| self.bind(&self.dummy.0.view, &self.dummy.1.view, h.2));
            let view = frame.texture.create_view(&Default::default());
            {
                let (vw, vh) = self.wins[k].size();
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                p.set_viewport(0.0, 0.0, vw as f32, vh as f32, 0.0, 1.0);
                p.set_pipeline(&self.p_out[&fmt]);
                p.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint16);
                for (bg, vb) in &parti {
                    p.set_bind_group(0, bg, &[]);
                    p.set_vertex_buffer(0, vb.slice(..));
                    p.draw_indexed(0..self.icount, 0, 0..1);
                }
                if let (Some((vb, n, _)), Some(hbg)) = (&hnd, &hbg) {
                    p.set_pipeline(&self.p_hnd[&fmt]);
                    p.set_bind_group(0, hbg, &[]);
                    p.set_vertex_buffer(0, vb.slice(..));
                    p.draw(0..4, 0..*n);
                }
            }
            frames.push((k, frame));
        }
        tappa!(5);
        let t_invio = std::time::Instant::now();
        if let (Some(k), Some(t)) = (tslot, &self.timer) {
            let n = TAPPE + 1 + chi.len() * 2;
            enc.resolve_query_set(&t.qs, 0..n as u32, &t.res, 0);
            enc.copy_buffer_to_buffer(&t.res, 0, &t.rd[k].0, 0, n as u64 * 8);
        }
        if let (Some(k), Some(t)) = (tslot, &mut self.timer) { t.chi[k] = chi; }
        self.queue.submit([enc.finish()]);
        self.prg.inviato();
        self.blb.inviato();
        if let (Some(k), Some(t)) = (tslot, &self.timer) {
            let (buf, st) = &t.rd[k];
            st.store(1, Ordering::Release);
            let st = st.clone();
            buf.map_async(wgpu::MapMode::Read, .., move |r| st.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release));
        }
        for k in copied {
            let pv = &self.previews[&k];
            pv.state.store(1, Ordering::Release);
            let st = pv.state.clone();
            pv.buf.map_async(wgpu::MapMode::Read, .., move |r| st.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release));
        }
        if let (Some(k), Some(r)) = (rec_slot, self.rec.as_ref()) {
            let (buf, st, _) = &r.slots[k];
            st.store(1, Ordering::Release);
            let st = st.clone();
            buf.map_async(wgpu::MapMode::Read, .., move |res| st.store(if res.is_ok() { 2 } else { 0 }, Ordering::Release));
        }
        let drawn = !frames.is_empty();
        for (k, f) in frames {
            self.wins[k].window.pre_present_notify();
            self.queue.present(f);
        }
        self.invio = t_invio.elapsed().as_secs_f64();
        drawn
    }

    fn view(&self, s: Src) -> &wgpu::TextureView {
        match s {
            Src::Nero => &self.black.view,
            Src::Bus(k) => &self.bus[k].view,
            Src::Small(k) => &self.small.bus[k].view,
            Src::Chan(n) => self.chan_view(n).unwrap_or(&self.black.view),
        }
    }

    /// 1 se dell'alfa della sorgente non si tiene conto (bus e canali che coprono il quadro)
    fn solid(&self, s: Src) -> f32 {
        match s { Src::Chan(n) => if self.opaque.get(n).copied().unwrap_or(false) { 1.0 } else { 0.0 }, _ => 1.0 }
    }

    /// l'immagine di un canale com'e' stata disegnata l'ultima volta
    fn chan_view(&self, n: usize) -> Option<&wgpu::TextureView> {
        if let Some(v) = self.alias.get(n)?.as_ref() { return Some(v); }
        let set = if self.pv_drawn[n] { &self.small.chan } else { &self.chan };
        set.get(n).and_then(|t| t.as_ref()).map(|t| &t.view)
    }

    /// canali che cominciano una dissolvenza: la foto di quello che si vedeva, prima che i generatori lo cambino
    fn foto_dissolvenze(&mut self, enc: &mut wgpu::CommandEncoder, sc: &Scene) {
        for k in 0..self.sfuma.len() {
            if self.sfuma[k].foto.is_some() && !sc.chans.iter().any(|c| c.ch == k && c.dis.n != 0) { self.libere.extend(self.sfuma[k].foto.take()); }
        }
        for cd in sc.chans.iter().filter(|c| c.dis.n != 0) {
            while self.sfuma.len() <= cd.ch { self.sfuma.push(Sfuma::default()); }
            if self.sfuma[cd.ch].n == cd.dis.n { continue; }
            self.sfuma[cd.ch].n = cd.dis.n;
            let Some(v) = self.chan_view(cd.ch).cloned() else { self.libere.extend(self.sfuma[cd.ch].foto.take()); continue };
            let (w, h) = self.res;
            let t = self.sfuma[cd.ch].foto.take().or_else(|| self.libere.pop()).unwrap_or_else(|| (mk_tex(&self.device, w, h, FMT, true), mk_tex(&self.device, w, h, FMT, true)));
            let op = self.solid(Src::Chan(cd.ch));
            let u = self.ubuf(&[0.0, op, 0.0, 1.0]);
            let bg = self.bind(&v, &self.black.view, u);
            Self::pass(enc, &t.0.view, &self.p_dis, Some(&bg));
            self.sfuma[cd.ch].opaca = op > 0.5;
            self.sfuma[cd.ch].foto = Some(t);
        }
    }

    /// il canale appena disegnato, mescolato con la foto di prima
    fn dissolvi(&mut self, enc: &mut wgpu::CommandEncoder, cd: &ChanDraw) {
        if cd.dis.n == 0 || cd.pv || self.sfuma.get(cd.ch).is_none_or(|s| s.foto.is_none()) { return; }
        let Some(v) = self.chan_view(cd.ch).cloned() else { return };
        let (op, vuoto) = (self.solid(Src::Chan(cd.ch)), if cd.dis.vuoto { 1.0 } else { 0.0 });
        let u = self.ubuf(&[cd.dis.k, 0.0, op, vuoto]);
        let s = &self.sfuma[cd.ch];
        let (foto, esce) = s.foto.as_ref().unwrap();
        let bg = self.bind(&foto.view, &v, u);
        Self::pass(enc, &esce.view, &self.p_dis, Some(&bg));
        let (esce, opaca) = (esce.view.clone(), s.opaca && op > 0.5 && !cd.dis.vuoto);
        self.alias[cd.ch] = Some(esce);
        self.opaque[cd.ch] = opaca;
    }

    /// l'immagine che un Blob guarda: un canale, oppure tutti quelli in onda tranne i Blob (cosi' non si riprende
    /// da solo), coi loro fader e fusioni ma senza la transizione del crossfader, come nella pagina
    fn guardata(&mut self, enc: &mut wgpu::CommandEncoder, sc: &Scene, cd: &ChanDraw) -> wgpu::TextureView {
        let nero = self.black.view.clone();
        if let Some(n) = cd.blb.canale() {
            return if n != cd.ch && sc.chans.iter().any(|c| c.ch == n) { self.chan_view(n).cloned().unwrap_or(nero) } else { nero };
        }
        let on: Vec<(&ChanDraw, f32)> = sc.chans.iter().filter(|c| c.gk != crate::engine::GK_BLOB)
            .map(|c| (c, c.a * match c.bus { 0 => 1.0 - sc.xf, 1 => sc.xf, _ => 1.0 })).filter(|(c, a)| *a > 0.0005 && self.chan_view(c.ch).is_some()).collect();
        let cover = on.iter().rposition(|(c, a)| c.blend == 0 && *a >= 0.9995 && self.opaque[c.ch]);
        let mut cur = cover.and_then(|k| self.chan_view(on[k].0.ch)).cloned().unwrap_or(nero);
        if cd.pv && self.small.scratch.is_empty() { let (w, h) = self.small.res; self.small.scratch = (0..5).map(|_| mk_tex(&self.device, w, h, FMT, true)).collect(); }
        for (k, (c, a)) in on.iter().enumerate().skip(cover.map_or(0, |k| k + 1)) {
            let src = Src::Chan(c.ch);
            let u = self.ubuf(&[c.blend as f32, *a, self.solid(src), 0.0]);
            let bg = self.bind(&cur, self.view(src), u);
            let dst = &(if cd.pv { &self.small.scratch } else { &self.scratch })[3 + k % 2].view;
            Self::pass(enc, dst, if c.blend == 0 && !self.full_path { &self.p_bl0 } else { &self.p_bl }, Some(&bg));
            cur = dst.clone();
        }
        cur
    }

    /// i canali di un bus uno sopra l'altro (composeBus), partendo da `from`; `base`: prima delle
    /// due texture del bus. Un canale pieno, opaco e in blend normale copre quello che ha sotto:
    /// si parte da li' senza nessun passaggio
    fn compose(&mut self, enc: &mut wgpu::CommandEncoder, sc: &Scene, bus: u8, base: Src, from: Src) -> Src {
        let on: Vec<&ChanDraw> = sc.chans.iter().filter(|c| c.bus == bus && c.a > 0.0005 && self.chan_view(c.ch).is_some()).collect();
        let cover = on.iter().rposition(|c| c.blend == 0 && c.a >= 0.9995 && self.opaque[c.ch]);
        let mut cur = cover.map_or(from, |k| Src::Chan(on[k].ch));
        let other = match base { Src::Small(k) => Src::Small(k + 1), Src::Bus(k) => Src::Bus(k + 1), s => s };
        for cd in on.iter().skip(cover.map_or(0, |k| k + 1)) {
            let src = Src::Chan(cd.ch);
            let u = self.ubuf(&[cd.blend as f32, cd.a, self.solid(src), 0.0]);
            let bg = self.bind(self.view(cur), self.view(src), u);
            let dst = if cur == base { other } else { base };
            Self::pass(enc, self.view(dst), if cd.blend == 0 && !self.full_path { &self.p_bl0 } else { &self.p_bl }, Some(&bg));
            cur = dst;
        }
        cur
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riempimento_sulla_parte_ritagliata() {
        // 1920x1080 senza ritaglio su 16:9: tutti e tre uguali
        for f in 0..3 { assert_eq!(fit_scale(16.0 / 9.0, 1920, 1080, f, [0.0; 4]), [1.0, 1.0]); }
        // tolto il 10 % a destra e a sinistra la parte rimasta e' piu' stretta dell'uscita:
        // riempi la allarga (scala x < 1 = si campiona meno sorgente), intera lascia bande ai lati
        let crop = [0.1, 0.0, 0.1, 0.0];
        let cover = fit_scale(16.0 / 9.0, 1920, 1080, 0, crop);
        assert!(cover[0] == 1.0 && cover[1] < 1.0);
        let contain = fit_scale(16.0 / 9.0, 1920, 1080, 1, crop);
        assert!(contain[0] > 1.0 && contain[1] == 1.0);
        assert_eq!(fit_scale(16.0 / 9.0, 1920, 1080, 2, crop), [1.0, 1.0]);
        let (cw, chh) = crop_wh(crop);
        assert!((cw - 0.8).abs() < 1e-6 && chh == 1.0);
    }

    #[test]
    fn misura_delle_anteprime() {
        assert_eq!(small_res(3840, 2160), (640, 360));
        assert_eq!(small_res(1920, 1080), (640, 360));
        assert_eq!(small_res(1366, 768), (683, 384));
        assert_eq!(small_res(500, 300), (500, 300));
    }

    fn comp() -> Comp {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::PRIMARY };
        let inst = wgpu::Instance::new(d);
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
        let f = wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::RG11B10UFLOAT_RENDERABLE | wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_features: ad.features() & f, ..Default::default() })).unwrap();
        Comp::build(inst, ad, dev, q, 0)
    }

    fn casi() -> Vec<(&'static str, serde_json::Value)> {
        use serde_json::json;
        let lava = json!({ "ch": 0, "src": "lava", "bus": "A", "fader": 1 });
        let tes = |bus: &str, blend: &str, f: f64| json!({ "ch": 1, "src": "tessuto", "bus": bus, "blend": blend, "fader": f });
        vec![
            ("lava da sola", json!({ "ch": [lava] })),
            ("lava e tessuto coperto", json!({ "ch": [json!({ "ch": 0, "src": "plasma", "bus": "A", "fader": 1 }), tes("A", "source-over", 1.0)] })),
            ("tessuto overlay al 60%", json!({ "ch": [lava, tes("A", "overlay", 0.6)] })),
            ("tessuto normale al 40%", json!({ "ch": [lava, tes("A", "source-over", 0.4)] })),
            ("corde in somma", json!({ "ch": [lava, json!({ "ch": 1, "src": "corde", "bus": "A", "blend": "lighter", "fader": 1 })] })),
            ("dissolvenza a meta'", json!({ "xf": 0.3, "ch": [lava, tes("B", "source-over", 1.0)] })),
            ("tutto su B", json!({ "xf": 1, "ch": [lava, tes("B", "source-over", 1.0)] })),
            ("canale T", json!({ "ch": [lava, tes("T", "screen", 0.7)] })),
            ("master a meta'", json!({ "master": 0.5, "ch": [lava] })),
            ("zoom 0,5", json!({ "ch": [lava, json!({ "ch": 1, "src": "plasma", "bus": "A", "fader": 1, "fx": { "zoom": 0.5 } })] })),
            ("tinta e contrasto", json!({ "ch": [json!({ "ch": 0, "src": "lava", "bus": "A", "fader": 1, "fx": { "fhue": 80, "con": 150 } })] })),
            ("blur", json!({ "ch": [json!({ "ch": 0, "src": "tessuto", "bus": "A", "fader": 1, "fx": { "blur": 8 } })] })),
            ("programma: contrasto, caleidoscopio, glitch", json!({ "ch": [lava], "prog": { "con": 0.6, "kal": 1, "gli": 0.8, "lim": 0.5 } })),
            ("niente", json!({ "ch": [json!({ "ch": 0, "src": "plasma", "bus": "A", "fader": 0 })] })),
        ]
    }

    fn eng(c: &serde_json::Value, res: (u32, u32)) -> crate::engine::Engine {
        use serde_json::json;
        let mut e = crate::engine::Engine::new(std::path::PathBuf::from("C:/video"), 3);
        e.handle(&json!({ "cmd": "regia.model", "res": { "w": res.0, "h": res.1 } })).unwrap();
        for x in c["ch"].as_array().unwrap() { let mut m = x.clone(); m["cmd"] = json!("ch.set"); e.handle(&m).unwrap(); }
        e.handle(&json!({ "cmd": "xf", "v": c["xf"].as_f64().unwrap_or(0.0) })).unwrap();
        if c["prog"].is_object() { let mut m = c["prog"].clone(); m["cmd"] = json!("prog"); e.handle(&m).unwrap(); }
        if let Some(m) = c["master"].as_f64() { e.handle(&json!({ "cmd": "master", "v": m })).unwrap(); }
        e
    }

    /// con la scheda video vera: le scorciatoie danno la stessa immagine di tutti i passaggi
    /// cargo test --release -p gaia-video scorciatoie -- --ignored --nocapture
    #[test]
    #[ignore]
    fn scorciatoie_stessa_immagine() {
        let mut c = comp();
        let mut bad = Vec::new();
        for (name, v) in casi() {
            let mut shot = |full: bool| {
                c.full_path = full;
                c.res = (0, 0);
                c.tes = crate::tessuto::Gpu::new(&c.device, FMT);
                c.lava = crate::lava::Gpu::new(&c.device);
                c.cde = crate::corde::Gpu::new(&c.device, FMT);
                c.previews.clear();
                let mut e = eng(&v, (1280, 720));
                let mut out = Vec::new();
                for k in 0..14 {
                    e.tick(10.0 + k as f64 / 60.0, 1.0 / 60.0, (0.0, false));
                    let mut sc = e.scene(&[]);
                    if !full { sc.lighten(&Default::default(), &[("pgm".into(), 1280)]); }
                    let pv: Vec<(String, u32)> = if k == 13 { vec![("pgm".into(), 1280)] } else { vec![] };
                    c.render(&sc, &[], &pv, None);
                }
                let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                c.collect_previews();
                for p in c.take_previews() { out = p.3; }
                out
            };
            let (a, b) = (shot(true), shot(false));
            assert_eq!(a.len(), 1280 * 720 * 4);
            let d: Vec<u8> = a.chunks(4).zip(b.chunks(4)).map(|(x, y)| (0..3).map(|i| x[i].abs_diff(y[i])).max().unwrap()).collect();
            let (max, med) = (*d.iter().max().unwrap(), d.iter().map(|x| *x as f64).sum::<f64>() / d.len() as f64);
            let lum = a.chunks(4).map(|x| x[0] as f64 + x[1] as f64 + x[2] as f64).sum::<f64>() / d.len() as f64 / 3.0;
            eprintln!("{name:26} differenza max {max} media {med:.4} (luminosita' media {lum:.1})");
            if max > 2 { bad.push(name); }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    /// un effetto di canale non spegne nessun generatore (fino al 28/12 sette Tessuti diventavano vuoti)
    /// cargo test --release -p gaia-video effetti_su_ogni -- --ignored --nocapture
    #[test]
    #[ignore]
    fn effetti_su_ogni_generatore() {
        use serde_json::json;
        let mut c = comp();
        c.cel.aspetta(); c.tst.aspetta(); c.vel.aspetta(); c.cd2.aspetta(); c.cr2.aspetta(); c.ril.aspetta(); c.lne.aspetta(); c.rtt.aspetta(); c.flu.aspetta(); c.dat.aspetta(); c.prc.aspetta(); c.gri.aspetta(); c.plx.aspetta(); c.wfr.aspetta(); c.cri.aspetta(); c.mic.aspetta(); c.tav.aspetta(); c.blb.aspetta(); c.sp2.aspetta(); c.cri.in_fila = true; c.wfr.in_fila = true; c.plx.in_fila = true;
        let mut vuoti = Vec::new();
        for src in gaia_link::regia::GENS {
            // testi e creste (quelle vecchie) si preparano in un altro thread: provati col motore intero
            if ["black", "text", "spectra", "strobe", "testi", "creste"].contains(&src) { continue; }
            // il Blob disegna sopra quello che guarda: gli serve un altro canale, col fader giu'
            let mut e = eng(&json!({ "ch": [json!({ "ch": 0, "src": src, "bus": "A", "fader": 1, "fx": { "zoom": 1.2 }, "blob": { "can": 2 } }), json!({ "ch": 1, "src": "bars", "bus": "A", "fader": 0 })] }), (640, 360));
            for k in 0..40 {
                e.tick(10.0 + k as f64 / 30.0, 1.0 / 30.0, (0.0, false));
                let (mut need, mut used) = (Default::default(), Vec::new());
                e.guardati(&mut need, &mut used);
                let mut sc = e.scene(&used);
                sc.lighten(&need, &[]);
                c.render(&sc, &[], &if k == 39 { vec![("pgm".into(), 320)] } else { vec![] }, None);
            }
            let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
            c.collect_previews();
            let max = c.take_previews().iter().flat_map(|p| p.3.chunks(4).map(|x| x[0].max(x[1]).max(x[2])).collect::<Vec<_>>()).max().unwrap_or(0);
            eprintln!("{src:10} {max}");
            if max < 20 { vuoti.push(src); }
        }
        assert!(vuoti.is_empty(), "{vuoti:?}");
    }

    /// dissolvenza dentro il canale, visibilita' e fusioni della griglia VJ
    /// cargo test --release -p gaia-video dissolvenza_nel_canale -- --ignored --nocapture
    #[test]
    #[ignore]
    fn dissolvenza_nel_canale() {
        use serde_json::json;
        let mut c = comp();
        let mut e = eng(&json!({ "ch": [json!({ "ch": 0, "src": "solid", "color": "#ff0000", "bus": "A", "fader": 1 })] }), (640, 360));
        let mut t = 10.0;
        let mut foto = |e: &mut crate::engine::Engine, s: f64| {
            let n = (s * 30.0).round() as usize;
            for k in 0..n {
                t += 1.0 / 30.0;
                e.tick(t, 1.0 / 30.0, (0.0, false));
                let mut sc = e.scene(&[]);
                sc.lighten(&Default::default(), &[]);
                c.render(&sc, &[], &if k + 1 == n { vec![("pgm".into(), 320)] } else { vec![] }, None);
            }
            let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
            c.collect_previews();
            let p = c.take_previews().pop().unwrap().3;
            let q = [p[320 * 90 * 4 + 640], p[320 * 90 * 4 + 641], p[320 * 90 * 4 + 642]].map(|x| x as i32);
            eprintln!("{q:?}");
            if q[0] < q[2] && s < 0.0 { [q[2], q[1], q[0]] } else { q }
        };
        let vicino = |a: [i32; 3], b: [i32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 14);
        let ok = |a: [i32; 3], b: [i32; 3]| assert!(vicino(a, b) || vicino([a[2], a[1], a[0]], b), "{a:?} invece di {b:?}");
        ok(foto(&mut e, 0.2), [255, 0, 0]);
        // rosso -> verde in 1 s: a meta' meta' e meta'
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "color": "#00ff00", "dis": 1.0 })).unwrap();
        ok(foto(&mut e, 0.5 + 1.0 / 30.0), [128, 128, 0]);
        // interrotta: riparte da quello che si vede
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "color": "#ffffff", "dis": 1.0 })).unwrap();
        ok(foto(&mut e, 1.0 / 30.0), [128, 128, 0]);
        ok(foto(&mut e, 1.2), [255, 255, 255]);
        // verso il vuoto, poi fermo a nero
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "", "dis": 1.0 })).unwrap();
        ok(foto(&mut e, 0.5 + 1.0 / 30.0), [128, 128, 128]);
        ok(foto(&mut e, 0.8), [0, 0, 0]);
        // fusioni nuove sopra un grigio, e il velo
        e.handle(&json!({ "cmd": "ch.set", "ch": 0, "src": "solid", "color": "#808080" })).unwrap();
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "src": "solid", "color": "#404040", "bus": "A", "fader": 1, "blend": "add50" })).unwrap();
        ok(foto(&mut e, 0.1), [160, 160, 160]);
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "blend": "diff50" })).unwrap();
        ok(foto(&mut e, 0.1), [96, 96, 96]);
        e.handle(&json!({ "cmd": "ch.set", "ch": 1, "blend": "subtract" })).unwrap();
        ok(foto(&mut e, 0.1), [64, 64, 64]);
        e.handle(&json!({ "cmd": "vj", "vis": [1, 0] })).unwrap();
        ok(foto(&mut e, 0.5), [128, 128, 128]);
        e.handle(&json!({ "cmd": "vj" })).unwrap();
        ok(foto(&mut e, 0.5), [64, 64, 64]);
    }

    /// slice, maschere, contrasto: l'uscita registrata punto per punto
    /// cargo test --release -p gaia-video slice_e_maschere -- --ignored --nocapture
    #[test]
    #[ignore]
    fn slice_e_maschere() {
        use serde_json::json;
        let mut c = comp();
        let mut e = eng(&json!({ "ch": [json!({ "ch": 0, "src": "solid", "color": "#c0c0c0", "bus": "A", "fader": 1 })] }), (640, 360));
        let mut t = 10.0;
        // luce (0..255) nei punti chiesti; `n` fotogrammi, con una pausa per il filo delle maschere
        let mut foto = |e: &mut crate::engine::Engine, o: serde_json::Value, n: usize, pt: &[(f64, f64)]| {
            e.handle(&json!({ "cmd": "regia.model", "outputs": [o] })).unwrap();
            let rq = RecReq { src: "o1".into(), w: 640, h: 360, pts: 0.0 };
            for k in 0..n {
                t += 1.0 / 30.0;
                e.tick(t, 1.0 / 30.0, (0.0, false));
                let mut sc = e.scene(&[]);
                sc.lighten(&Default::default(), &[]);
                c.render(&sc, &e.outputs.clone(), &[], if k + 1 == n { Some(&rq) } else { None });
                // senza finestre l'uscita si disegna solo registrando: un giro in piu' chiede la maschera
                if k + 2 >= n { std::thread::sleep(std::time::Duration::from_millis(60)); }
            }
            let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
            c.collect_previews();
            let y = c.take_rec().pop().unwrap().0;
            let v: Vec<i32> = pt.iter().map(|p| ((y[(p.1 * 360.0) as usize * 640 + (p.0 * 640.0) as usize] as f64 - 16.0) * 255.0 / 219.0).round() as i32).collect();
            eprintln!("{v:?}");
            v
        };
        let mezza = |x0: f64, x1: f64| json!({ "corners": [[x0, 0], [x1, 0], [x1, 1], [x0, 1]], "n": 2, "off": [[0,0],[0,0],[0,0],[0,0]] });
        let pt = [(0.25, 0.5), (0.75, 0.5), (0.02, 0.02)];
        let ok = |a: Vec<i32>, b: [i32; 3]| assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 6), "{a:?} invece di {b:?}");
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "" }), 2, &pt), [192, 192, 192]);
        // principale spenta, una slice a destra
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mainOn": false, "sl": [{ "on": true, "map": mezza(0.5, 1.0) }, { "on": false, "map": mezza(0.0, 0.5) }] }), 2, &pt), [0, 192, 0]);
        // contrasto 0 = grigio a meta', solo dove c'e' immagine
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "con": 0, "map": mezza(0.0, 0.5) }), 2, &pt), [128, 0, 128]);
        // maschera inversa a sinistra: il primo fotogramma resta com'era, poi si vede solo dentro
        let q = |x0: f64, x1: f64, inv: bool| json!({ "on": true, "inv": inv, "fe": 0, "nodes": [{ "p": [x0, 0.2] }, { "p": [x1, 0.2] }, { "p": [x1, 0.8] }, { "p": [x0, 0.8] }] });
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "" }), 1, &pt), [192, 192, 192]);
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mk": [q(0.1, 0.4, true)] }), 1, &pt), [192, 192, 192]);
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mk": [q(0.1, 0.4, true)] }), 1, &pt), [192, 0, 0]);
        // normale: nero dentro; cambiata, per un fotogramma resta quella di prima
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mk": [q(0.6, 0.9, false)] }), 1, &pt), [192, 0, 0]);
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mk": [q(0.6, 0.9, false)] }), 1, &pt), [192, 0, 192]);
        // uscita mai vista con una maschera: nero finche' non e' pronta
        ok(foto(&mut e, json!({ "id": 9, "src": "pgm", "mon": "" }), 1, &pt), [192, 192, 192]);
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mk": [q(0.6, 0.9, false)] }), 1, &pt), [0, 0, 0]);
        ok(foto(&mut e, json!({ "id": 1, "src": "pgm", "mon": "", "mk": [q(0.6, 0.9, false)] }), 1, &pt), [192, 0, 192]);
    }

    /// il Blob guarda il master o un canale, anche col fader giu', e ci trova le macchie
    /// cargo test --release -p gaia-video blob_guarda -- --ignored --nocapture
    #[test]
    #[ignore]
    fn blob_guarda_gli_altri_canali() {
        use serde_json::json;
        let mut c = comp();
        c.blb.aspetta();
        // bianco pieno sotto, Blob sopra senza grafica: si vede quello che guarda
        let foto = |c: &mut Comp, can: usize, f0: f64, f1: f64, bus: &str, xf: f64| {
            let muto = json!({ "can": can, "dim": 0, "spt": 0, "sbox": 0, "slin": 0, "stxt": 0, "sctr": 0 });
            let mut e = eng(&json!({ "xf": xf, "ch": [json!({ "ch": 0, "src": "blob", "bus": "T", "fader": 1, "blob": muto }), json!({ "ch": 1, "src": "solid", "color": "#ff0000", "bus": bus, "fader": f0 }), json!({ "ch": 2, "src": "solid", "color": "#0000ff", "bus": bus, "fader": f1 })] }), (640, 360));
            for k in 0..6 {
                e.tick(10.0 + k as f64 / 30.0, 1.0 / 30.0, (0.0, false));
                let (mut need, mut used) = (Default::default(), Vec::new());
                e.guardati(&mut need, &mut used);
                let mut sc = e.scene(&used);
                sc.lighten(&need, &[]);
                c.render(&sc, &[], &if k == 5 { vec![("pgm".into(), 320)] } else { vec![] }, None);
            }
            let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
            c.collect_previews();
            let p = c.take_previews().pop().unwrap().3;
            [p[320 * 90 * 4 + 640], p[320 * 90 * 4 + 641], p[320 * 90 * 4 + 642]].map(|x| x as i32)
        };
        let vicino = |a: [i32; 3], b: [i32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 6);
        for (can, f0, f1, bus, xf, vuole) in [(0, 1.0, 0.0, "A", 0.0, [255, 0, 0]), (0, 1.0, 1.0, "A", 0.0, [0, 0, 255]), (0, 1.0, 0.5, "A", 0.0, [128, 0, 128]), (0, 1.0, 0.0, "B", 0.0, [0, 0, 0]), (0, 1.0, 0.0, "B", 0.5, [128, 0, 0]), (2, 0.0, 1.0, "A", 0.0, [255, 0, 0]), (3, 1.0, 0.0, "A", 0.0, [0, 0, 255]), (1, 1.0, 1.0, "A", 0.0, [0, 0, 0])] {
            let v = foto(&mut c, can, f0, f1, bus, xf);
            eprintln!("can {can} fader {f0} {f1} bus {bus} xf {xf}: {v:?}");
            assert!(vicino(v, vuole) || vicino([v[2], v[1], v[0]], vuole), "{v:?} {vuole:?}");
        }
    }

    #[test]
    #[ignore]
    fn micelio_ridotto() {
        use serde_json::json;
        // Protezione fps su Micelio: ms e luce, normale e ridotto, a 60 e a 15 fotogrammi al secondo.
        // `cargo test --release micelio_ridotto -- --ignored --nocapture`; MIC_DIR = cartella per le immagini
        let dir = std::env::var("MIC_DIR").ok();
        let mut c = comp();
        c.mic.aspetta();
        for (nome, v) in [("veli", json!({})), ("mandala", json!({ "vari": 0, "seme": 15, "copie": 5, "dist": 1.9, "pie": 0.85 })), ("rete", json!({ "vari": 6 })), ("sbieco", json!({ "vol": 0.8, "yaw": -28, "pit": -38 }))] {
            for (dt, lite) in [(1.0 / 60.0, false), (1.0 / 60.0, true), (1.0 / 15.0, false), (1.0 / 15.0, true)] {
                let mut e = eng(&json!({ "ch": [json!({ "ch": 0, "src": "micelio", "bus": "A", "fader": 1, "micelio": v })] }), (1920, 1080));
                let (mut t, mut ms, mut luce, mut ultima) = (10.0, Vec::new(), Vec::new(), None);
                for k in 0..90 {
                    t += dt;
                    e.tick(t, dt, (0.0, false));
                    let (mut need, mut used) = (Default::default(), Vec::new());
                    e.guardati(&mut need, &mut used);
                    let mut sc = e.scene(&used);
                    let pv: Vec<(String, u32)> = if k >= 80 { vec![("pgm".into(), 640)] } else { vec![] };
                    sc.lighten(&need, &pv);
                    for d in &mut sc.chans { d.lite = lite as u8; }
                    c.render(&sc, &[], &pv, None);
                    let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                    std::thread::sleep(std::time::Duration::from_millis(12));
                    c.collect_previews();
                    if let (Some(g), true) = (c.take_gpu_ms(), k > 40) { ms.push(g.iter().take(3).sum::<f64>()); }
                    if let Some(p) = c.take_previews().pop() { luce.push(p.3.chunks(4).map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 765.0).sum::<f64>() / (p.3.len() / 4) as f64); ultima = Some((p.1, p.2, p.3)); }
                }
                ms.sort_by(f64::total_cmp);
                let l = luce.iter().sum::<f64>() / luce.len().max(1) as f64;
                eprintln!("{nome:8} {:2.0} fps {}  {:6.2} ms  luce {l:.4}", 1.0 / dt, if lite { "ridotto" } else { "normale" }, ms.get(ms.len() / 2).copied().unwrap_or(f64::NAN));
                if let (Some(d), Some((w, h, p))) = (&dir, ultima) { std::fs::write(format!("{d}/{nome}-{:.0}-{lite}-{w}x{h}.rgba", 1.0 / dt), p).unwrap(); }
            }
        }
    }

    #[test]
    #[ignore]
    fn peso_di_ogni_tessuto() {
        use serde_json::json;
        // la Protezione fps misura davvero ogni Tessuto? ms del canale contro ms di tutti i generatori, e da quando disegna
        let mut c = comp();
        c.misura = true;
        for s in ["tessuto", "lava", "cellule", "testi", "veli", "corde2", "creste2", "rilievo", "linee", "rette", "fluido", "dati", "processi", "griglie", "plexus", "wireframe", "cristalli", "micelio", "tavole", "blob", "spectra2"] {
            let mut e = eng(&json!({ "ch": [{ "ch": 0, "src": s, "bus": "T", "fader": 1 }] }), (1920, 1080));
            let (mut t, mut r, t0, mut dopo) = (10.0, Vec::new(), std::time::Instant::now(), f64::NAN);
            while r.len() < 40 && t0.elapsed().as_secs_f64() < 8.0 {
                t += 1.0 / 60.0;
                e.tick(t, 1.0 / 60.0, (0.0, false));
                let sc = e.scene(&[]);
                c.render(&sc, &[], &[], None);
                let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                std::thread::sleep(std::time::Duration::from_millis(5));
                c.collect_previews();
                if let (Some((_, m)), Some(g)) = (c.take_prot_ms(), c.take_gpu_ms()) {
                    let x = m.get(&0).copied().unwrap_or(f64::NAN);
                    if x > 0.05 { if dopo.is_nan() { dopo = t0.elapsed().as_secs_f64(); } r.push((x, g[0] + g[1])); }
                }
            }
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
            let m = r.get(r.len() / 2).copied().unwrap_or((f64::NAN, f64::NAN));
            eprintln!("peso {s:10} canale {:5.2} ms, generatori {:5.2} ms, disegna dopo {dopo:.1} s", m.0, m.1);
        }
    }

    #[test]
    #[ignore]
    fn tessuti_ridotti_uguali() {
        use serde_json::json;
        // ogni Tessuto ai tre livelli della Protezione fps: ms e luce. Da ridotto deve costare meno e avere la stessa luce
        let mut c = comp();
        for s in ["tessuto", "lava", "cellule", "testi", "veli", "corde2", "creste2", "rilievo", "linee", "rette", "fluido", "dati", "processi", "griglie", "plexus", "wireframe", "cristalli", "micelio", "tavole", "blob", "spectra2"] {
            // TES = solo questi
            if std::env::var("TES").is_ok_and(|f| !f.split(',').any(|x| x == s)) { continue; }
            // un motore solo, acceso da un po': i livelli si alternano, cosi' l'animazione conta uguale per tutti
            let mut o = vec![(0.0, 0.0); 3];
            let mut e = eng(&json!({ "ch": [{ "ch": 0, "src": s, "bus": "T", "fader": 1 }] }), (1920, 1080));
            let mut t = 10.0;
            for (giro, liv) in [0u8, 1, 2, 0, 2, 1, 0].into_iter().enumerate() {
                let (mut ms, mut luce) = (Vec::new(), Vec::new());
                let (t0, ti) = (std::time::Instant::now(), t);
                while luce.len() < 16 && t0.elapsed().as_secs_f64() < 5.0 {
                    t += 1.0 / 30.0;
                    e.tick(t, 1.0 / 30.0, (0.0, false));
                    let mut sc = e.scene(&[]);
                    for d in &mut sc.chans { d.lite = liv; }
                    c.render(&sc, &[], &[("pgm".into(), 320)], None);
                    let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                    std::thread::sleep(std::time::Duration::from_millis(4));
                    c.collect_previews();
                    let g = c.take_gpu_ms().map(|g| g[0] + g[1]);
                    if let (Some(p), true) = (c.take_previews().pop(), t > ti + 0.4 && g.is_some_and(|g| g > 0.3)) {
                        ms.push(g.unwrap());
                        luce.push(p.3.chunks(4).map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 765.0).sum::<f64>() / (p.3.len() / 4) as f64);
                    }
                }
                ms.sort_by(f64::total_cmp);
                // il primo giro scalda e basta
                if giro > 0 { let q = &mut o[liv as usize]; q.0 += ms.get(ms.len() / 2).copied().unwrap_or(f64::NAN) / 2.0; q.1 += luce.iter().sum::<f64>() / luce.len().max(1) as f64 / 2.0; }
            }
            let k = |i: usize| (o[i].1 / o[0].1 - 1.0) * 100.0;
            eprintln!("uguale {s:10} {:5.1} / {:5.1} / {:5.1} ms, luce {:.3} {:+.0}% {:+.0}%", o[0].0, o[1].0, o[2].0, o[0].1, k(1), k(2));
        }
    }

    #[test]
    #[ignore]
    fn composizioni_ridotte() {
        use serde_json::json;
        // tre layer come nel set del 30/12, ai tre livelli della Protezione fps: ms della scheda video a 1080p
        let mut c = comp();
        c.mic.aspetta();
        for v in [["micelio", "tavole", "rilievo"], ["micelio", "fluido", "linee"], ["rilievo", "micelio", "fluido"], ["cristalli", "veli", "rilievo"], ["processi", "tavole", "fluido"], ["plexus", "fluido", "linee"], ["micelio", "micelio", "rilievo"]] {
            // COMBO = solo le composizioni che cominciano cosi'
            if std::env::var("COMBO").is_ok_and(|f| !v.join("+").starts_with(&f)) { continue; }
            let mut o = Vec::new();
            for liv in 0..3u8 {
                let ch: Vec<_> = v.iter().enumerate().map(|(i, s)| json!({ "ch": i, "src": s, "bus": "T", "fader": 1, "blend": if i == 0 { "source-over" } else { "screen" } })).collect();
                let mut e = eng(&json!({ "ch": ch }), (1920, 1080));
                let (mut t, mut ms) = (10.0, Vec::new());
                for k in 0..60 {
                    t += 1.0 / 60.0;
                    e.tick(t, 1.0 / 60.0, (0.0, false));
                    let (mut need, mut used) = (Default::default(), Vec::new());
                    e.guardati(&mut need, &mut used);
                    let mut sc = e.scene(&used);
                    for d in &mut sc.chans { d.lite = liv; }
                    c.render(&sc, &[], &[], None);
                    let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                    std::thread::sleep(std::time::Duration::from_millis(6));
                    c.collect_previews();
                    if let (Some(g), true) = (c.take_gpu_ms(), k > 25) { ms.push(g.iter().take(3).sum::<f64>()); }
                }
                ms.sort_by(f64::total_cmp);
                o.push(format!("{:5.1}", ms.get(ms.len() / 2).copied().unwrap_or(f64::NAN)));
            }
            eprintln!("{:30} intero/720/540: {} ms", v.join(" + "), o.join(" / "));
        }
    }

    /// catalogo di Gaia (docs/catalogo-gaia.md): disegna ogni look di plancia/catalogo/regia.json a 1080p con una
    /// musica finta a 120 bpm e misura luminosita', movimento, colore, lampi e peso; salva miniatura e misure.
    /// A pezzi, uno dopo l'altro: CAT_DA=0 CAT_N=40 CAT_OUT=cartella
    /// cargo test --release -p gaia-video catalogo_misura -- --ignored --nocapture
    #[test]
    #[ignore]
    fn catalogo_misura() {
        use serde_json::{json, Value};
        let env = |k: &str| std::env::var(k).ok();
        let (da, n) = (env("CAT_DA").and_then(|x| x.parse().ok()).unwrap_or(0usize), env("CAT_N").and_then(|x| x.parse().ok()).unwrap_or(3usize));
        let out = std::path::PathBuf::from(env("CAT_OUT").expect("CAT_OUT"));
        let cat: Value = serde_json::from_str(&catalogo_testo()).unwrap();
        let mut c = comp();
        c.cel.aspetta(); c.tst.aspetta(); c.vel.aspetta(); c.cd2.aspetta(); c.cr2.aspetta(); c.ril.aspetta(); c.lne.aspetta(); c.rtt.aspetta(); c.flu.aspetta(); c.dat.aspetta(); c.prc.aspetta(); c.gri.aspetta(); c.plx.aspetta(); c.wfr.aspetta(); c.cri.aspetta(); c.mic.aspetta(); c.tav.aspetta(); c.blb.aspetta(); c.sp2.aspetta(); c.cri.in_fila = true; c.wfr.in_fila = true; c.plx.in_fila = true;
        const DT: f64 = 1.0 / 20.0;
        let (mut t, mut righe) = (10.0, serde_json::Map::new());
        for l in cat["look"].as_array().unwrap().iter().skip(da).take(n) {
            let (id, g) = (l["id"].as_str().unwrap(), l["gen"].as_str().unwrap());
            if g == "spectra" { continue; } // la disegna la CPU dallo spettro vero: qui resterebbe nera
            let mut ch = json!({ "ch": 0, "src": g, "bus": "A", "fader": 1 });
            if let Some(k) = l["campo"].as_str().filter(|k| !k.is_empty()) { ch[k] = l["valori"].clone(); }
            if g == "blob" { ch["blob"]["can"] = json!(2); }
            // le tavole si disegnano in 7-12 s: qui si guardano finite
            if g == "tavole" { ch["tavole"]["cdur"] = json!(1.0); }
            let mut e = eng(&json!({ "ch": [ch, json!({ "ch": 1, "src": "plasma", "bus": "A", "fader": 0 })] }), (1920, 1080));
            e.audio_cfg.src = "in:".into();
            let (mut foto, mut ms) = (Vec::<Vec<u8>>::new(), Vec::new());
            // creste, testi e micelio preparano i dati in altri thread: si da' loro tempo vero
            let lento = ["creste", "creste2", "testi", "micelio"].contains(&g);
            let (mut su, mut rumore) = (crate::audio_in::Suono::default(), 1u32);
            for k in 0..130 {
                // gli ultimi 30 a 60 al secondo: il peso vero, le simulazioni a 20 recuperano piu' passi per volta
                let dt = if k < 100 { DT } else { 1.0 / 60.0 };
                if g == "spectra2" {
                    // cassa, basso, accordo e piatti: lo Spectra vuole i campioni, non solo le bande
                    for i in 0..(dt * 48000.0) as usize {
                        let x = t + i as f64 / 48000.0;
                        let (b, h, w) = (x % 0.5, (x + 0.25) % 0.5, x * std::f64::consts::TAU);
                        rumore ^= rumore << 13; rumore ^= rumore >> 17; rumore ^= rumore << 5;
                        let piatto = (rumore as f64 / u32::MAX as f64 - 0.5) * (-h * 40.0).exp() * 0.35;
                        let cassa = (std::f64::consts::TAU * (50.0 * b + 6.0 * (1.0 - (-b * 30.0).exp()))).sin() * (-b * 9.0).exp() * 0.5;
                        let acc = |d: f64| [220.0, 277.2, 329.6, 440.0, 880.0, 1760.0].iter().enumerate().map(|(n, f)| (w * f * d).sin() / (n + 1) as f64).sum::<f64>() * 0.1;
                        let m = cassa + (w * 110.0).sin() * 0.12 + piatto;
                        su.metti((m + acc(1.0)) as f32, (m + acc(1.003)) as f32);
                    }
                    c.sp2.suono = Some(su.clone());
                }
                t += dt;
                let colpo = (-((t % 0.5) * 9.0)).exp() as f32;
                e.audio_raw = Some([0.25 + 0.6 * colpo, 0.35, 0.3 + 0.25 * (-((t + 0.25) % 0.5 * 14.0) as f32).exp()]);
                e.tick(t, dt, (0.0, false));
                let (mut need, mut used) = (Default::default(), Vec::new());
                e.guardati(&mut need, &mut used);
                let mut sc = e.scene(&used);
                let misura = (60..100).contains(&k);
                let pv: Vec<(String, u32)> = if misura { vec![("pgm".into(), 320)] } else { vec![] };
                sc.lighten(&need, &pv);
                c.render(&sc, &[], &pv, None);
                let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                if lento { std::thread::sleep(std::time::Duration::from_millis(12)); }
                c.collect_previews();
                if let (Some(g), true) = (c.take_gpu_ms(), k > 108) { ms.push(g.iter().take(3).sum::<f64>()); }
                if let Some(p) = c.take_previews().pop() { foto.push(p.3); }
            }
            assert!(foto.len() > 20, "{id}: {} immagini", foto.len());
            let lum = |p: &[u8]| (0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64) / 255.0;
            let medie: Vec<f64> = foto.iter().map(|f| f.chunks(4).map(lum).sum::<f64>() / (f.len() / 4) as f64).collect();
            let luce = medie.iter().sum::<f64>() / medie.len() as f64;
            let mossa = foto.windows(2).map(|w| w[0].chunks(4).zip(w[1].chunks(4)).map(|(a, b)| (lum(a) - lum(b)).abs()).sum::<f64>() / (w[0].len() / 4) as f64).sum::<f64>() / (foto.len() - 1) as f64 / DT;
            // lampi: salite della luminosita' media di almeno il 10% del pieno seguite da una discesa uguale
            let (mut lampi, mut giu, mut su, mut sale) = (0, medie[0], medie[0], false);
            for m in &medie {
                if sale { su = su.max(*m); if su - m > 0.1 { sale = false; giu = *m; lampi += 1; } } else { giu = giu.min(*m); if m - giu > 0.1 { sale = true; su = *m; } }
            }
            // colore: 12 spicchi della ruota pesati per saturazione e luce, sull'ultima immagine e su quella a meta'
            let (mut ruota, mut sat, mut np, mut bianchi) = ([0f64; 12], 0.0, 0.0, 0.0);
            for f in [&foto[foto.len() / 2], foto.last().unwrap()] {
                for p in f.chunks(4) {
                    let [r, g, b] = [p[0], p[1], p[2]].map(|x| x as f64 / 255.0);
                    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
                    let d = mx - mn;
                    np += 1.0;
                    if lum(p) > 0.85 { bianchi += 1.0; }
                    if d < 0.04 { continue; }
                    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
                    ruota[(h * 2.0).round() as usize % 12] += d;
                    sat += d;
                }
            }
            let tot = ruota.iter().sum::<f64>().max(1e-9);
            ms.sort_by(|a, b| a.total_cmp(b));
            let q = |x: f64| (x * 1000.0).round() / 1000.0;
            let m = json!({ "luce": q(luce), "moto": q(mossa), "lampi_s": q(lampi as f64 / (foto.len() as f64 * DT)), "sat": q(sat / np), "bianchi": q(bianchi / np), "ruota": ruota.map(|x| (x / tot * 100.0).round()), "gpu_ms": q(ms.get(ms.len() / 2).copied().unwrap_or(0.0)) });
            eprintln!("{id:44} {m}");
            let mut j = Vec::new();
            let _ = jpeg_encoder::Encoder::new(&mut j, 72).encode(foto.last().unwrap(), 320, 180, jpeg_encoder::ColorType::Rgba);
            std::fs::write(out.join(format!("{}.jpg", id.replace('/', "--"))), j).unwrap();
            righe.insert(id.into(), m);
        }
        std::fs::write(out.join(format!("misure-{da:03}.json")), Value::Object(righe).to_string()).unwrap();
    }

    /// le 8 manopole dei Tessuti (gaia-link/src/manopole.rs) su un look per Tessuto: si gira ognuna dal centro ai due
    /// estremi con la musica finta. Per ogni estremo: luce, bianchi, ms della scheda video, quanto cambia
    /// l'immagine e lo scatto piu' grande mentre gira (volte la differenza solita fra due fotogrammi).
    /// MAN_GEN=lava,linee (vuoto = tutti), MAN_LOOK=n, MAN_SOLO=1 un parametro per volta
    /// cargo test --release -p gaia-video manopole_misura -- --ignored --nocapture
    #[test]
    #[ignore]
    fn manopole_misura() {
        use gaia_link::manopole as man;
        use serde_json::{json, Value};
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let cat: Value = serde_json::from_str(&catalogo_testo()).unwrap();
        let (gens, nl, solo) = (env("MAN_GEN"), env("MAN_LOOK").parse().unwrap_or(0usize), !env("MAN_SOLO").is_empty());
        let mut c = comp();
        c.cel.aspetta(); c.tst.aspetta(); c.vel.aspetta(); c.cd2.aspetta(); c.cr2.aspetta(); c.ril.aspetta(); c.lne.aspetta(); c.rtt.aspetta(); c.flu.aspetta(); c.dat.aspetta(); c.prc.aspetta(); c.gri.aspetta(); c.plx.aspetta(); c.wfr.aspetta(); c.cri.aspetta(); c.mic.aspetta(); c.tav.aspetta(); c.blb.aspetta(); c.sp2.aspetta(); c.cri.in_fila = true; c.wfr.in_fila = true; c.plx.in_fila = true;
        for (g, tab) in man::TUTTI {
            if !gens.is_empty() && !gens.split(',').any(|x| x == g) { continue; }
            let dati = cat["generatori"].as_array().unwrap().iter().find(|x| x["key"] == g).unwrap();
            let l = cat["look"].as_array().unwrap().iter().filter(|x| x["gen"] == g).nth(nl).unwrap();
            let campo = l["campo"].as_str().unwrap();
            let par = |k: &str| dati["par"].as_array().unwrap().iter().find(|p| p["k"] == k).unwrap_or_else(|| panic!("{g}: {k}"));
            eprintln!("\n== {}", l["id"].as_str().unwrap());
            let mut casi: Vec<(String, Vec<man::Voce>)> = vec![("com'e'".into(), vec![])];
            for (k, v) in tab.iter().enumerate() {
                if solo { casi.extend(v.iter().map(|x| (format!("{} {}", man::NOMI[k], x.0), vec![*x]))); } else if !v.is_empty() { casi.push((man::NOMI[k].into(), v.to_vec())); }
            }
            let mut centro: Vec<u8> = Vec::new();
            for (nome, voci) in casi {
                for fine in if voci.is_empty() { vec![0.5] } else { vec![0.0, 1.0] } {
                    let mut val = l["valori"].clone();
                    if g == "blob" { val["can"] = json!(2); }
                    if g == "tavole" { val["cdur"] = json!(0.6); }
                    let base: Vec<f64> = voci.iter().map(|x| val[x.0].as_f64().or(par(x.0)["base"].as_f64()).unwrap()).collect();
                    let mut e = eng(&json!({ "ch": [{ "ch": 0, "src": g, "bus": "A", "fader": 1, campo: val }, { "ch": 1, "src": "plasma", "bus": "A", "fader": 0 }] }), (1280, 720));
                    e.audio_cfg.src = "in:".into();
                    let mut su = crate::audio_in::Suono::default();
                    let (mut t, mut prima, mut ms, mut gira, mut fermo, mut foto) = (10.0f64, Vec::<u8>::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
                    for f in 0..64 {
                        if (30..50).contains(&f) && !voci.is_empty() {
                            let p = 0.5 + (fine - 0.5) * (f - 29) as f64 / 20.0;
                            let o: serde_json::Map<String, Value> = voci.iter().zip(&base).map(|(x, b)| {
                                let (q, v) = (par(x.0), man::valore(x.1, *b, p));
                                let v = v.clamp(q["min"].as_f64().unwrap(), q["max"].as_f64().unwrap());
                                (x.0.to_string(), json!(if q["unita"] == "n" { v.round() } else { v }))
                            }).collect();
                            e.handle(&json!({ "cmd": "ch.set", "ch": 0, campo: o })).unwrap();
                        }
                        // lo Spectra vuole i campioni: cassa, basso e un accordo
                        if g == "spectra2" {
                            for i in 0..1600 {
                                let x = t + i as f64 / 48000.0;
                                let w = x * std::f64::consts::TAU;
                                let m = (w * 55.0).sin() * (-(x % 0.5) * 9.0).exp() * 0.5 + [110.0, 220.0, 277.2, 440.0, 1760.0, 5200.0].iter().map(|f| (w * f).sin() * 0.06).sum::<f64>();
                                su.metti(m as f32, m as f32);
                            }
                            c.sp2.suono = Some(su.clone());
                        }
                        t += 1.0 / 30.0;
                        let colpo = (-((t % 0.5) * 9.0)).exp() as f32;
                        e.audio_raw = Some([0.25 + 0.6 * colpo, 0.35, 0.3]);
                        e.tick(t, 1.0 / 30.0, (0.0, false));
                        let (mut need, mut used) = (Default::default(), Vec::new());
                        e.guardati(&mut need, &mut used);
                        let mut sc = e.scene(&used);
                        let pv: Vec<(String, u32)> = if f >= 18 { vec![("pgm".into(), 320)] } else { vec![] };
                        sc.lighten(&need, &pv);
                        c.render(&sc, &[], &pv, None);
                        let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                        if ["creste2", "testi", "micelio"].contains(&g) { std::thread::sleep(std::time::Duration::from_millis(6)); }
                        // MAN_PAUSA=20: lascia respirare la scheda se c'e' un motore in onda
                        std::thread::sleep(std::time::Duration::from_millis(env("MAN_PAUSA").parse().unwrap_or(0)));
                        c.collect_previews();
                        if let (Some(x), true) = (c.take_gpu_ms(), f > 51) { ms.push(x.iter().take(3).sum::<f64>()); }
                        let Some(p) = c.take_previews().pop().map(|p| p.3) else { continue };
                        if !prima.is_empty() {
                            let d = p.iter().zip(&prima).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / p.len() as f64;
                            if (30..52).contains(&f) { gira.push(d) } else if f < 30 { fermo.push(d) }
                        }
                        if f > 51 { foto = p.clone(); }
                        prima = p;
                    }
                    for v in [&mut ms, &mut gira, &mut fermo] { v.sort_by(|a, b| a.total_cmp(b)); }
                    let med = |v: &Vec<f64>| v.get(v.len() / 2).copied().unwrap_or(0.0);
                    let lum = |p: &[u8]| (0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64) / 255.0;
                    let n = foto.len() as f64 / 4.0;
                    let luce = foto.chunks(4).map(lum).sum::<f64>() / n;
                    let bianchi = foto.chunks(4).filter(|p| lum(p) > 0.85).count() as f64 / n;
                    if voci.is_empty() { centro = foto.clone(); }
                    let cambia = foto.iter().zip(&centro).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / foto.len() as f64;
                    let (giro, solito) = (gira.last().copied().unwrap_or(0.0), med(&gira).max(med(&fermo)).max(0.3));
                    eprintln!("{:26} {}  luce {luce:.3} bianchi {:4.1}%  {:4.1} ms  cambia {cambia:5.1}  scatto {:4.1}x ({giro:.1}){}", nome, if fine < 0.5 { "<" } else if fine > 0.5 { ">" } else { "=" }, bianchi * 100.0, med(&ms), giro / solito,
                        if giro / solito > 4.0 && giro > 3.0 { "  SCATTA" } else { "" });
                }
            }
        }
    }

    /// da un look a un altro con una rampa di 1,5 s (rampe.rs): per ogni Tessuto lo scatto piu' grande mentre va, in
    /// volte la differenza solita fra due fotogrammi, e i ms peggiori. RAMPA_UNO=1 un parametro per volta: dice chi
    /// ricostruisce la scena. MAN_GEN e MAN_PAUSA come sopra
    /// cargo test --release -p gaia-video rampe_misura -- --ignored --nocapture
    #[test]
    #[ignore]
    fn rampe_misura() {
        use serde_json::{json, Value};
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let cat: Value = serde_json::from_str(&catalogo_testo()).unwrap();
        let (gens, uno, pausa) = (env("MAN_GEN"), !env("RAMPA_UNO").is_empty(), env("MAN_PAUSA").parse::<u64>().unwrap_or(0));
        let mut c = comp();
        c.cel.aspetta(); c.tst.aspetta(); c.vel.aspetta(); c.cd2.aspetta(); c.cr2.aspetta(); c.ril.aspetta(); c.lne.aspetta(); c.rtt.aspetta(); c.flu.aspetta(); c.dat.aspetta(); c.prc.aspetta(); c.gri.aspetta();
        for (g, _) in gaia_link::manopole::TUTTI {
            if !gens.is_empty() && !gens.split(',').any(|x| x == g) || ["blob", "spectra2"].contains(&g) { continue; }
            let l: Vec<&Value> = cat["look"].as_array().unwrap().iter().filter(|x| x["gen"] == g).collect();
            let campo = l[0]["campo"].as_str().unwrap();
            let (a, b) = (l[0]["valori"].as_object().unwrap(), l[l.len() / 2]["valori"].as_object().unwrap());
            let mut casi: Vec<(String, Value)> = vec![("look".into(), json!(b))];
            if uno { casi = b.iter().filter(|(k, v)| a.get(*k) != Some(v)).map(|(k, v)| (k.clone(), json!({ k.as_str(): v }))).collect(); }
            for (nome, dove) in casi {
                let mut e = eng(&json!({ "ch": [{ "ch": 0, "src": g, "bus": "A", "fader": 1, campo: a }] }), (960, 540));
                let (mut t, mut prima, mut fermo, mut gira, mut ms) = (10.0f64, Vec::<u8>::new(), Vec::new(), Vec::new(), 0f64);
                for f in 0..(if uno { 48 } else { 90 }) {
                    if f == 24 { e.handle(&json!({ "cmd": "ch.set", "ch": 0, campo: dove, "ramp": if uno { 0.6 } else { 1.5 } })).unwrap(); }
                    if f == 25 && e.state()["ch"][0]["ramp"].is_null() { break; } // solo valori che scattano
                    t += 1.0 / 30.0;
                    e.tick(t, 1.0 / 30.0, (0.0, false));
                    let (mut need, mut used) = (Default::default(), Vec::new());
                    e.guardati(&mut need, &mut used);
                    let mut sc = e.scene(&used);
                    let pv: Vec<(String, u32)> = if f >= 12 { vec![("pgm".into(), 320)] } else { vec![] };
                    sc.lighten(&need, &pv);
                    let da = std::time::Instant::now();
                    c.render(&sc, &[], &pv, None);
                    let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                    if f > 26 { ms = ms.max(da.elapsed().as_secs_f64() * 1000.0); }
                    if ["creste2", "testi", "micelio"].contains(&g) { std::thread::sleep(std::time::Duration::from_millis(6)); }
                    std::thread::sleep(std::time::Duration::from_millis(pausa));
                    c.collect_previews();
                    let Some(p) = c.take_previews().pop().map(|p| p.3) else { continue };
                    if !prima.is_empty() {
                        let d = p.iter().zip(&prima).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / p.len() as f64;
                        // i primi fotogrammi dopo il comando sono quelli delle cose che scattano (Forma, Tipo)
                        if f < 24 { fermo.push(d) } else if f > 27 { gira.push(d) }
                    }
                    prima = p;
                }
                if gira.is_empty() { continue; }
                for v in [&mut gira, &mut fermo] { v.sort_by(|a, b| a.total_cmp(b)); }
                let med = |v: &Vec<f64>| v.get(v.len() / 2).copied().unwrap_or(0.0);
                let (giro, solito) = (*gira.last().unwrap(), med(&gira).max(med(&fermo)).max(0.3));
                if uno && giro / solito <= 3.0 { continue; }
                eprintln!("{g:10} {nome:8} scatto {:4.1}x ({giro:.1})  peggiore {ms:5.1} ms{}", giro / solito, if giro / solito > 4.0 && giro > 3.0 { "  SCATTA" } else { "" });
            }
        }
    }

    /// il catalogo della Regia, o un altro elenco di look dato da CAT_JSON (solo quelli nuovi, quello da installare)
    fn catalogo_testo() -> String {
        std::env::var("CAT_JSON").map(|f| std::fs::read_to_string(f).unwrap()).unwrap_or_else(|_| include_str!("../../plancia/catalogo/regia.json").into())
    }

    /// i look del catalogo sono fatti per questo motore: ogni sorgente esiste, ogni valore c'e' ed e' nei limiti
    #[test]
    fn catalogo_e_motore() {
        use serde_json::{json, Value};
        let cat: Value = serde_json::from_str(&catalogo_testo()).unwrap();
        for l in cat["look"].as_array().unwrap() {
            let (id, g, k) = (&l["id"], l["gen"].as_str().unwrap(), l["campo"].as_str().unwrap());
            let mut ch = json!({ "ch": 0, "src": g });
            if !k.is_empty() { ch[k] = l["valori"].clone(); }
            let e = eng(&json!({ "ch": [ch] }), (640, 360));
            assert!(matches!(e.chans[0].kind, Some(crate::engine::Kind::Gen(_) | crate::engine::Kind::Canvas)), "{id}: sorgente sconosciuta");
            let st = e.state();
            let ora = &st["ch"][0][k];
            for (p, v) in l["valori"].as_object().unwrap() {
                if p == "mix" && k == "cde" { continue; }
                let uguale = match (v.as_f64(), ora[p].as_f64()) { (Some(a), Some(b)) => (a - b).abs() < 1e-3 * a.abs().max(1.0), _ => *v == ora[p] || v.as_str().is_some_and(|s| ora[p].as_str().is_some_and(|o| o.eq_ignore_ascii_case(s))) };
                assert!(uguale, "{id}: {p} = {v}, il motore ha {}", ora[p]);
            }
        }
    }

    /// tempi a 4K, prima e dopo: cargo test --release -p gaia-video misura_mix -- --ignored --nocapture
    #[test]
    #[ignore]
    fn misura_mix() {
        let mut c = comp();
        for (name, v) in casi() {
            for full in [true, false] {
                c.full_path = full;
                let mut e = eng(&v, (3840, 2160));
                let mut best = [f64::MAX; 6];
                for k in 0..48 {
                    e.tick(10.0 + k as f64 / 60.0, 1.0 / 60.0, (0.0, false));
                    let mut sc = e.scene(&[]);
                    if !full { sc.lighten(&Default::default(), &[]); }
                    c.render(&sc, &[], &[], None);
                    let _ = c.device.poll(wgpu::PollType::wait_indefinitely());
                    c.collect_previews();
                    if let (Some(g), true) = (c.take_gpu_ms(), k > 12) {
                        let t = g.iter().sum::<f64>();
                        if t < best[5] { best = [g[0], g[1], g[2], g[3], g[4], t]; }
                    }
                }
                eprintln!("{name:26} {} {:5.1} ms (generatori {:.1} canali {:.1} mix {:.1})", if full { "prima" } else { "dopo " }, best[5], best[0], best[1], best[2]);
            }
        }
    }
}
