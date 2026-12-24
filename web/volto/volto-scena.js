/**
 * volto-scena.js - la scena del volto di Gaia: particelle WebGL2, nessuna dipendenza.
 *
 * Le particelle vivono sulla sfera dell'anima e, quando Gaia ascolta o parla, diventano il suo
 * viso (Emersione, decisione del 23/12/2026 in docs/AVATAR-VOLTO.md di TD4Gaia). La usano la
 * pagina web/volto/index.html e, attraverso quella, il widget "Volto" della Plancia.
 *
 *   const v = await creaVolto(canvas, { n: 6000 });
 *   v.stato({ soul, voiceStatus, tts: { text, ts }, thought });   // quando arriva qualcosa
 *   v.modo('auto' | 'volto' | 'sfera');
 */
import { loadGNMHead } from './gnm-head.js';
import { VoltoDiGaia, Emersione, animaDa } from './gaia-volto.js';

const VS = `#version 300 es
in vec3 aPos; in vec4 aCol;
uniform mat4 uPV; uniform float uSize;
out vec4 vCol;
void main(){
  gl_Position = uPV * vec4(aPos, 1.0);
  gl_Position.z -= 0.0012 * gl_Position.w;  // un filo davanti alla pelle, per il test di profondita'
  gl_PointSize = clamp(uSize / gl_Position.w, 1.0, 24.0);
  vCol = aCol;
}`;
const FS = `#version 300 es
precision mediump float;
in vec4 vCol; out vec4 o;
void main(){
  vec2 d = gl_PointCoord * 2.0 - 1.0; float r = dot(d, d);
  if (r > 1.0) discard;
  float a = vCol.a * (1.0 - r) * (1.0 - r);
  o = vec4(vCol.rgb * a, a);
}`;

// la testa come superficie solo di profondita': le particelle dietro (nuca, bulbi sotto le palpebre)
// spariscono come in un volto vero. uPush la manda indietro finche' il viso non e' emerso.
const VS_MESH = `#version 300 es
in vec3 aPos; uniform mat4 uPV; uniform float uPush;
void main(){ gl_Position = uPV * vec4(aPos - vec3(0.0, 0.0, uPush), 1.0); }`;
const FS_MESH = `#version 300 es
precision mediump float; out vec4 o; void main(){ o = vec4(0.0); }`;

const MOOD_DEFAULT = [110, 200, 255];
const COLLO = 0.13;  // sotto quest'altezza del template (metri) niente particelle: il mento e' a 0,20

// dove mettere le particelle (template, metri): tante su occhi, bocca e naso, poche su nuca e collo
const OCCHI = [[0.032, 0.303, 0.10], [-0.032, 0.303, 0.10]], BOCCA = [0, 0.232, 0.12], NASO = [0, 0.265, 0.135];
const d3 = (x, y, z, c) => Math.hypot(x - c[0], y - c[1], z - c[2]);
function pesoViso(x, y, z, reg) {
  if (y < COLLO) return 0;
  if (reg === 'iris' || reg === 'pupil' || reg === 'sclera') return 1;
  const occhio = Math.min(d3(x, y, z, OCCHI[0]), d3(x, y, z, OCCHI[1]));
  let p = z > 0.06 ? 0.55 : z > 0 ? 0.35 : 0.12;          // fronte / lati / nuca (coperta dalla testa)
  if (occhio < 0.035) p = 1;
  else if (d3(x, y, z, BOCCA) < 0.04 || d3(x, y, z, NASO) < 0.035) p = Math.max(p, 0.9);
  if (y < 0.19) p *= 0.6;                                // collo
  return p;
}

/**
 * Il posto di ogni particella sulla sfera: punti di Fibonacci (uniformi) assegnati in modo da
 * rispettare la direzione della sua casa vista dal centro del viso. Cosi' il viso "spinge fuori"
 * dalla sfera senza incroci, e la sfera resta piena e uniforme (con la sola direzione della casa
 * le particelle si ammassano dove il volto e' piu' fitto).
 */
function sferaUniforme(casa, C, n) {
  const d = new Float32Array(n * 3), az = new Float32Array(n), yy = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const o = i * 3, x = casa[o] - C[0], y = casa[o + 1] - C[1], z = casa[o + 2] - C[2], l = Math.hypot(x, y, z) || 1;
    yy[i] = y / l; az[i] = Math.atan2(x, z);
  }
  const perY = Array.from({ length: n }, (_, i) => i).sort((a, b) => yy[b] - yy[a]);
  const fib = i => { const y = 1 - 2 * (i + 0.5) / n, r = Math.sqrt(1 - y * y), t = i * 2.399963229728653; return [Math.sin(t) * r, y, Math.cos(t) * r]; };
  const banda = Math.max(1, Math.round(Math.sqrt(n)));
  for (let s = 0; s < n; s += banda) {
    const e = Math.min(n, s + banda);
    const part = perY.slice(s, e).sort((a, b) => az[a] - az[b]);
    const pts = []; for (let i = s; i < e; i++) pts.push(fib(i));
    pts.sort((a, b) => Math.atan2(a[0], a[2]) - Math.atan2(b[0], b[2]));
    part.forEach((p, j) => d.set(pts[j], p * 3));
  }
  return d;
}
const clamp01 = v => (v < 0 ? 0 : v > 1 ? 1 : v);

// il payload _brain del Node-RED non ha mood_rgb, solo il nome del mood: stessi colori della
// Plancia (plancia/src/70-gaia-mqtt.js, MOOD_INKS e MOOD_ALIAS)
const MOOD_INKS = { neutra: [0, 255, 204], calm: [80, 230, 190], stress: [255, 115, 85], social: [255, 195, 100], curiosity: [190, 135, 255] };
const MOOD_ALIAS = { serena: 'calm', sofferente: 'stress', instabile: 'stress', viva: 'social', stabile: 'neutra', neutrale: 'neutra' };
function moodRgb(s) {
  const m = s && s.mood_rgb;
  if (Array.isArray(m) && m.length >= 3) return m.slice(0, 3).map(Number);
  if (m && typeof m === 'object' && 'r' in m) return [+m.r, +m.g, +m.b];
  const k = String((s && s.mood) || '').toLowerCase();
  return MOOD_INKS[MOOD_ALIAS[k] || k] || MOOD_DEFAULT;
}

function shader(gl, type, src) {
  const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
  return s;
}

function prospettiva(fov, asp, near, far) {
  const f = 1 / Math.tan(fov / 2), nf = 1 / (near - far);
  return [f / asp, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) * nf, -1, 0, 0, 2 * far * near * nf, 0];
}
function guarda(eye, c) { // vista con su = +Y
  let zx = eye[0] - c[0], zy = eye[1] - c[1], zz = eye[2] - c[2], l = Math.hypot(zx, zy, zz); zx /= l; zy /= l; zz /= l;
  let xx = zz, xy = 0, xz = -zx; l = Math.hypot(xx, xz) || 1; xx /= l; xz /= l;
  const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
  return [xx, yx, zx, 0, xy, yy, zy, 0, xz, yz, zz, 0,
    -(xx * eye[0] + xy * eye[1] + xz * eye[2]), -(yx * eye[0] + yy * eye[1] + yz * eye[2]), -(zx * eye[0] + zy * eye[1] + zz * eye[2]), 1];
}
function mul4(a, b) { // colonna-maggiore: a*b
  const o = new Float32Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
    let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s;
  }
  return o;
}

export async function creaVolto(canvas, { url = new URL('./gnm-head.bin', import.meta.url).href, n = 12000, seme = 7, carattere = 0.9, modo = 'auto', dimensione = 1, conSfera = true } = {}) {
  const gl = canvas.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false, depth: true });
  if (!gl) throw new Error('WebGL2 non disponibile');
  const head = await loadGNMHead(url);
  const volto = new VoltoDiGaia(head, { seme, carattere });
  const em = new Emersione(head, n, { skip: ['cornea', 'socket', 'gums', 'teeth', 'tongue'], peso: pesoViso });
  const C = [0, 0.285, 0.03], R = head.regions;  // centro del viso (fra occhi e bocca), non della testa
  const reg = em.campioni.region, IRIS = R.indexOf('iris'), PUPIL = R.indexOf('pupil'), SCLERA = R.indexOf('sclera');

  const dir = sferaUniforme(em.casa, C, n), fase = new Float32Array(n), collo = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    fase[i] = (i * 2.399963) % 6.2832;
    collo[i] = clamp01((em.casa[i * 3 + 1] - COLLO) / 0.08);  // il collo sfuma verso il basso
  }

  const prog = gl.createProgram();
  gl.attachShader(prog, shader(gl, gl.VERTEX_SHADER, VS)); gl.attachShader(prog, shader(gl, gl.FRAGMENT_SHADER, FS));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  const uPV = gl.getUniformLocation(prog, 'uPV'), uSize = gl.getUniformLocation(prog, 'uSize');
  const vao = gl.createVertexArray(); gl.bindVertexArray(vao);
  const bPos = gl.createBuffer(), bCol = gl.createBuffer();
  const pos = new Float32Array(n * 3), col = new Float32Array(n * 4), sfera = new Float32Array(n * 3);
  gl.bindBuffer(gl.ARRAY_BUFFER, bPos); gl.bufferData(gl.ARRAY_BUFFER, pos.byteLength, gl.DYNAMIC_DRAW);
  let loc = gl.getAttribLocation(prog, 'aPos'); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
  gl.bindBuffer(gl.ARRAY_BUFFER, bCol); gl.bufferData(gl.ARRAY_BUFFER, col.byteLength, gl.DYNAMIC_DRAW);
  loc = gl.getAttribLocation(prog, 'aCol'); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 4, gl.FLOAT, false, 0, 0);

  // maschera di profondita': tutti i triangoli tranne cornee (coprono l'iride) e cavita' degli occhi
  const progM = gl.createProgram();
  gl.attachShader(progM, shader(gl, gl.VERTEX_SHADER, VS_MESH)); gl.attachShader(progM, shader(gl, gl.FRAGMENT_SHADER, FS_MESH));
  gl.linkProgram(progM);
  if (!gl.getProgramParameter(progM, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(progM));
  const uPVm = gl.getUniformLocation(progM, 'uPV'), uPush = gl.getUniformLocation(progM, 'uPush');
  const vaoM = gl.createVertexArray(); gl.bindVertexArray(vaoM);
  const bMesh = gl.createBuffer(), bIdx = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, bMesh); gl.bufferData(gl.ARRAY_BUFFER, head.positions.byteLength, gl.DYNAMIC_DRAW);
  loc = gl.getAttribLocation(progM, 'aPos'); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
  const noM = new Set(['cornea', 'socket'].map(r => R.indexOf(r))), tri = head.triangles, keepT = [];
  for (let i = 0; i < tri.length; i += 3) if (!noM.has(head.region[tri[i]]) && !noM.has(head.region[tri[i + 1]]) && !noM.has(head.region[tri[i + 2]])) keepT.push(tri[i], tri[i + 1], tri[i + 2]);
  const idxM = Uint16Array.from(keepT);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, bIdx); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idxM, gl.STATIC_DRAW);
  gl.bindVertexArray(null);

  const S = {
    soul: null, anima: animaDa(null), rgb: MOOD_DEFAULT.slice(), rgbT: MOOD_DEFAULT.slice(), voce: 'idle', ttsTs: null,
    modo, k: modo === 'volto' ? 1 : 0, tieni: 0, livello: null, raf: 0, last: 0, fps: 0, ms: 0, t: 0, primo: true,
  };

  function stato(d) {
    if (!d) return;
    if (d.soul) { S.soul = d.soul; S.anima = animaDa(d.soul); S.rgbT = moodRgb(d.soul); }
    const vs = d.voiceStatus && (d.voiceStatus.status || d.voiceStatus);
    if (typeof vs === 'string') S.voce = vs;
    const tts = d.tts;
    if (tts && tts.text && tts.ts != null && tts.ts !== S.ttsTs) {
      const vecchio = S.ttsTs;
      S.ttsTs = tts.ts;
      // alla prima connessione arriva l'ultima frase gia' detta: non la si ripete
      const ts = +tts.ts, eta = Number.isFinite(ts) ? Date.now() - (ts < 1e12 ? ts * 1000 : ts) : 0;
      if (vecchio !== null || eta < 15000) parla(tts.text);
    }
    if (d.livello != null) { S.livello = +d.livello; if (S.livello > 0.01) S.tieni = Math.max(S.tieni, 3); }
  }
  function parla(testo) { const t = volto.parlaTesto(testo); S.tieni = Math.max(S.tieni, t + 6); return t; }

  function frame(now) {
    S.raf = requestAnimationFrame(frame);
    const dt = Math.min(0.1, S.last ? (now - S.last) / 1000 : 1 / 60); S.last = now; S.t += dt;
    const t0 = performance.now(), a = S.anima;

    // quanto volto: in auto emerge quando Gaia ascolta, pensa o parla, e resta qualche secondo
    S.tieni = Math.max(0, S.tieni - dt);
    if (S.voce === 'listening' || S.voce === 'processing') S.tieni = Math.max(S.tieni, 4);
    const kT = S.modo === 'volto' ? 1 : S.modo === 'sfera' ? 0 : (volto.parla || S.tieni > 0 ? 1 : 0);
    S.k += Math.sign(kT - S.k) * Math.min(Math.abs(kT - S.k), dt * (kT > S.k ? 0.55 : 0.22));
    for (let i = 0; i < 3; i++) S.rgb[i] += (S.rgbT[i] - S.rgb[i]) * Math.min(1, dt * 1.5);

    const P = volto.frame(dt, a, { livello: S.livello });
    head.computeNormals();
    const fv = head.gather(em.campioni, P), nv = head.gather(em.campioni, head.normals);

    // la sfera dell'anima: ruota piano, respira con l'energia, si increspa
    const th = S.t * (0.12 + 0.25 * a.energy), cs = Math.cos(th), sn = Math.sin(th);
    const Rr = 0.125 * (0.92 + 0.16 * a.energy) * (1 + 0.035 * Math.sin(S.t * 0.9));
    const inc = 0.02 + 0.06 * a.stress;
    for (let i = 0; i < n; i++) {
      const o = i * 3, x = dir[o], y = dir[o + 1], z = dir[o + 2];
      const r = Rr * (1 + inc * Math.sin(5 * y + S.t * 1.7 + fase[i]) * Math.sin(4 * x - S.t * 1.1));
      sfera[o] = C[0] + (x * cs + z * sn) * r; sfera[o + 1] = C[1] + y * r; sfera[o + 2] = C[2] + (-x * sn + z * cs) * r;
    }
    em.posizioni(sfera, fv, S.k, { curvatura: 0.03, normali: nv, out: pos });

    // colore: la sfera e' il mood, il volto e' luce tinta dal mood. Luce principale dall'alto a
    // sinistra (con la luce frontale il viso a punti e' piatto: naso e bocca spariscono), retro scuro
    const m = S.rgb.map(v => v / 255), B = em.b, vita = 0.55 + 0.45 * a.life;
    for (let i = 0; i < n; i++) {
      const b = B[i], o = i * 4, nx = nv[i * 3], ny = nv[i * 3 + 1], nz = nv[i * 3 + 2];
      const lam = clamp01(-0.45 * nx + 0.55 * ny + 0.70 * nz);
      const luce = (0.10 + 1.15 * lam * lam + 0.25 * clamp01(1 - Math.abs(nz)) * clamp01(nz + 0.6)) * clamp01(nz * 1.5 + 0.8);
      let w = 0.35, sh = luce, al = 0.85;
      const rg = reg[i];
      if (rg === IRIS) { w = 0.25; sh = 1.6; } else if (rg === PUPIL) { w = 0; sh = 0.12; } else if (rg === SCLERA) { w = 0.7; sh = 0.75; }
      const tw = 0.6 + 0.4 * Math.sin(S.t * 2.3 + fase[i] * 3);
      const fs = 0.5 + 0.5 * tw;  // sfera: scintilla
      for (let c = 0; c < 3; c++) {
        const faccia = (m[c] * (1 - w) + w) * sh;
        col[o + c] = (m[c] * fs * (1 - b) + faccia * b) * vita;
      }
      col[o + 3] = al * (0.55 + 0.45 * (1 - b) * tw + 0.65 * b) * (1 - b + b * collo[i]);
      // conSfera=false (dentro l'orbe del widget Gaia della Plancia): la sfera la disegna gia' la
      // Plancia, qui le particelle nascono man mano che arrivano sul viso
      if (!conSfera) {
        // e niente punti neri sopra il bagliore dell'orbe: le particelle in ombra diventano trasparenti
        const f = b * b, lum = clamp01(0.3 + Math.max(col[o], col[o + 1], col[o + 2]) * 1.6);
        col[o] *= f; col[o + 1] *= f; col[o + 2] *= f; col[o + 3] *= f * lum;
      }
    }

    const W = canvas.width, H = canvas.height;
    gl.viewport(0, 0, W, H);
    gl.clearColor(0, 0, 0, 0); gl.clearDepth(1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const asp = W / Math.max(1, H), fov = asp < 0.8 ? 0.62 / asp * 0.8 : 0.62;
    const eye = [C[0] + Math.sin(S.t * 0.07) * 0.05, C[1] + 0.01, C[2] + 0.62];
    const PV = mul4(prospettiva(fov, asp, 0.05, 5), guarda(eye, C));
    // 1. solo profondita': la testa di questo frame (spinta indietro finche' il viso non c'e')
    gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); gl.disable(gl.BLEND);
    gl.colorMask(false, false, false, false); gl.depthMask(true);
    gl.useProgram(progM); gl.bindVertexArray(vaoM);
    gl.uniformMatrix4fv(uPVm, false, PV); gl.uniform1f(uPush, (1 - S.k) * (1 - S.k) * 0.6);
    gl.bindBuffer(gl.ARRAY_BUFFER, bMesh); gl.bufferSubData(gl.ARRAY_BUFFER, 0, P);
    gl.drawElements(gl.TRIANGLES, idxM.length, gl.UNSIGNED_SHORT, 0);
    // 2. le particelle, sommate, senza scrivere profondita'
    gl.colorMask(true, true, true, true); gl.depthMask(false);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
    gl.useProgram(prog); gl.bindVertexArray(vao);
    gl.uniformMatrix4fv(uPV, false, PV);
    gl.uniform1f(uSize, 0.0042 * H * dimensione * (0.62 / fov) / Math.sqrt(n / 6000));
    gl.bindBuffer(gl.ARRAY_BUFFER, bPos); gl.bufferSubData(gl.ARRAY_BUFFER, 0, pos);
    gl.bindBuffer(gl.ARRAY_BUFFER, bCol); gl.bufferSubData(gl.ARRAY_BUFFER, 0, col);
    gl.drawArrays(gl.POINTS, 0, n);
    S.ms += (performance.now() - t0 - S.ms) * 0.05; S.fps += (1 / dt - S.fps) * 0.05;
  }

  const ro = new ResizeObserver(() => {
    const d = Math.min(2, window.devicePixelRatio || 1), r = canvas.getBoundingClientRect();
    canvas.width = Math.max(1, Math.round(r.width * d)); canvas.height = Math.max(1, Math.round(r.height * d));
  });
  ro.observe(canvas);
  S.raf = requestAnimationFrame(frame);

  return {
    stato, parla,
    modo(mo) { if (mo) S.modo = mo; return S.modo; },
    tace() { volto.tace(); S.tieni = 0; },
    info: () => ({ k: +S.k.toFixed(3), modo: S.modo, voce: S.voce, parla: volto.parla, rgb: S.rgbT.map(Math.round), soul: !!S.soul, fps: Math.round(S.fps), ms: +S.ms.toFixed(2), n, emerse: em.quanteEmerse(S.k) }),
    chiudi() { cancelAnimationFrame(S.raf); ro.disconnect(); },
  };
}
