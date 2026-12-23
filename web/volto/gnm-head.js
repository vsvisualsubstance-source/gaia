/**
 * gnm-head.js - motore minimo per GNM Head (Google, Apache 2.0). Nessuna dipendenza.
 * Unita': metri. Y in alto, il volto guarda +Z, la sinistra del SOGGETTO e' +X.
 */
const TYPES = { float32: Float32Array, int8: Int8Array, uint8: Uint8Array, uint16: Uint16Array };

export async function loadGNMHead(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`GNM: ${url} -> HTTP ${res.status}`);
  return parseGNMHead(await res.arrayBuffer());
}

export async function parseGNMHead(buf) {
  const m = new Uint8Array(buf, 0, 2);
  // Il file e' gzip; se il server lo ha gia' decompresso, si salta il passaggio.
  if (m[0] === 0x1f && m[1] === 0x8b) {
    buf = await new Response(new Blob([buf]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
  }
  const n = new DataView(buf).getUint32(0, true);
  const h = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n)));
  const a = {};
  for (const [k, t] of Object.entries(h.arrays)) a[k] = new TYPES[t.type](buf, 4 + n + t.offset, t.length);
  return new GNMHead(h, a);
}

/** Generatore casuale con seme: stesso seme = stesso volto. */
export function rng(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export class GNMHead {
  constructor(h, a) {
    this.vertexCount = h.vertexCount;
    this.idCount = h.idCount;
    this.expressionNames = h.expressionNames;
    this.regions = h.regions;
    this.region = a.region;        // Uint8 per vertice, indice in regions
    this.triangles = a.triangles;  // Uint16
    this.a = a;
    this.index = Object.fromEntries(h.expressionNames.map((k, i) => [k, i]));
    const V = this.vertexCount;
    // Le espressioni sono locali: si tengono solo i valori non nulli.
    this.sparse = h.expressionNames.map((_, e) => {
      const b = a.exBasis.subarray(e * 3 * V, (e + 1) * 3 * V), id = [], val = [];
      for (let c = 0; c < 3; c++) for (let v = 0; v < V; v++) {
        const q = b[c * V + v];
        if (q) { id.push(v * 3 + c); val.push(q * a.exScale[e]); }
      }
      return { id: Uint32Array.from(id), val: Float32Array.from(val) };
    });
    this.positions = new Float32Array(V * 3); // risultato di update()
    this.normals = new Float32Array(V * 3);   // risultato di computeNormals()
  }

  /** Coefficienti casuali plausibili. amount: 0 = volto medio, 1 = naturale, oltre 1.5 = caricatura. */
  randomIdentity(seed, amount = 1) {
    const r = rng(seed), out = new Float32Array(this.idCount);
    for (let i = 0; i < out.length; i++) {
      const g = Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r());
      out[i] = Math.max(-2.5, Math.min(2.5, g)) * amount;
    }
    return out;
  }

  /** Precalcola un'identita' (pochi ms). Da chiamare solo quando cambia. */
  buildIdentity(coef) {
    const { template, idBasis, idScale, jointTemplate, jointBasis } = this.a, V = this.vertexCount;
    const base = Float32Array.from(template), joints = Float32Array.from(jointTemplate);
    for (let k = 0; k < this.idCount; k++) {
      const w = coef[k] || 0;
      if (!w) continue;
      const s = w * idScale[k];
      for (let c = 0; c < 3; c++) {
        const o = (k * 3 + c) * V;
        for (let v = 0, p = c; v < V; v++, p += 3) base[p] += s * idBasis[o + v];
      }
      for (let j = 0; j < 12; j++) joints[j] += w * jointBasis[k * 12 + j];
    }
    return { base, joints };
  }

  /** Transizione economica tra due identita' gia' calcolate, t 0..1. out e' riutilizzabile. */
  mixIdentity(A, B, t, out = { base: new Float32Array(A.base.length), joints: new Float32Array(12) }) {
    for (let i = 0; i < out.base.length; i++) out.base[i] = A.base[i] + (B.base[i] - A.base[i]) * t;
    for (let i = 0; i < 12; i++) out.joints[i] = A.joints[i] + (B.joints[i] - A.joints[i]) * t;
    return out;
  }

  /**
   * Calcola this.positions.
   * identity: da buildIdentity/mixIdentity. expression: { nome: peso 0..1 }.
   * pose (radianti, tutti facoltativi): { neck:[x,y,z], head:[x,y,z], leftEye:[x,y,z], rightEye:[x,y,z] }
   *   x>0 guarda in basso, y>0 verso la sinistra del soggetto, z>0 inclina verso la spalla destra del soggetto.
   */
  update(identity, expression = {}, pose = {}) {
    const P = this.positions, W = this.a.skin, J = identity.joints;
    P.set(identity.base);
    for (const k in expression) {
      const w = expression[k], i = this.index[k];
      if (!w || i === undefined) continue;
      const { id, val } = this.sparse[i];
      for (let n = 0; n < id.length; n++) P[id[n]] += w * val[n];
    }
    const local = [pose.neck, pose.head, pose.leftEye, pose.rightEye];
    if (!local.some(r => r && (r[0] || r[1] || r[2]))) return P;
    const M = [], parent = [-1, 0, 1, 1];
    for (let j = 0; j < 4; j++) {
      const R = euler(local[j]), x = J[j * 3], y = J[j * 3 + 1], z = J[j * 3 + 2];
      const m = [];
      for (let r = 0; r < 3; r++) {
        const a = R[r * 3], b = R[r * 3 + 1], c = R[r * 3 + 2], p = [x, y, z][r];
        m.push(a, b, c, p - a * x - b * y - c * z);
      }
      M.push(parent[j] < 0 ? m : mul(M[parent[j]], m));
    }
    const B = new Float32Array(12);
    for (let v = 0; v < this.vertexCount; v++) {
      B.fill(0);
      for (let j = 0; j < 4; j++) {
        const w = W[v * 4 + j];
        if (w) for (let i = 0; i < 12; i++) B[i] += w * M[j][i];
      }
      const o = v * 3, x = P[o], y = P[o + 1], z = P[o + 2];
      P[o] = B[0] * x + B[1] * y + B[2] * z + B[3];
      P[o + 1] = B[4] * x + B[5] * y + B[6] * z + B[7];
      P[o + 2] = B[8] * x + B[9] * y + B[10] * z + B[11];
    }
    return P;
  }

  computeNormals() {
    const P = this.positions, N = this.normals, T = this.triangles;
    N.fill(0);
    for (let i = 0; i < T.length; i += 3) {
      const a = T[i] * 3, b = T[i + 1] * 3, c = T[i + 2] * 3;
      const ux = P[b] - P[a], uy = P[b + 1] - P[a + 1], uz = P[b + 2] - P[a + 2];
      const vx = P[c] - P[a], vy = P[c + 1] - P[a + 1], vz = P[c + 2] - P[a + 2];
      const x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
      for (const k of [a, b, c]) { N[k] += x; N[k + 1] += y; N[k + 2] += z; }
    }
    for (let i = 0; i < N.length; i += 3) {
      const l = Math.hypot(N[i], N[i + 1], N[i + 2]) || 1;
      N[i] /= l; N[i + 1] /= l; N[i + 2] /= l;
    }
    return N;
  }

  /** Distribuisce count particelle sulla superficie in base all'area. Le cornee sono escluse: coprono l'iride. */
  sampleSurface(count, seed = 1, skip = ['cornea', 'socket']) {
    const T = this.triangles, P = this.a.template, no = new Set(skip.map(s => this.regions.indexOf(s)));
    const cum = new Float64Array(T.length / 3);
    let tot = 0;
    for (let t = 0; t < cum.length; t++) {
      const [a, b, c] = [T[t * 3], T[t * 3 + 1], T[t * 3 + 2]];
      if (!no.has(this.region[a]) && !no.has(this.region[b]) && !no.has(this.region[c])) {
        const u = [0, 1, 2].map(i => P[b * 3 + i] - P[a * 3 + i]), v = [0, 1, 2].map(i => P[c * 3 + i] - P[a * 3 + i]);
        tot += Math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]);
      }
      cum[t] = tot;
    }
    const r = rng(seed), idx = new Uint16Array(count * 3), bary = new Float32Array(count * 3), region = new Uint8Array(count);
    for (let i = 0; i < count; i++) {
      const x = r() * tot;
      let lo = 0, hi = cum.length - 1;
      while (lo < hi) { const m = (lo + hi) >> 1; if (cum[m] > x) hi = m; else lo = m + 1; }
      const s = Math.sqrt(r()), q = r();
      idx.set([T[lo * 3], T[lo * 3 + 1], T[lo * 3 + 2]], i * 3);
      bary.set([1 - s, s * (1 - q), s * q], i * 3);
      region[i] = this.region[T[lo * 3]];
    }
    return { count, idx, bary, region };
  }

  /** Porta posizioni o normali dei vertici sulle particelle. */
  gather(samples, src, out = new Float32Array(samples.count * 3)) {
    const { idx, bary } = samples;
    for (let i = 0; i < idx.length; i += 3) {
      const a = idx[i] * 3, b = idx[i + 1] * 3, c = idx[i + 2] * 3, u = bary[i], v = bary[i + 1], w = bary[i + 2];
      out[i] = src[a] * u + src[b] * v + src[c] * w;
      out[i + 1] = src[a + 1] * u + src[b + 1] * v + src[c + 1] * w;
      out[i + 2] = src[a + 2] * u + src[b + 2] * v + src[c + 2] * w;
    }
    return out;
  }
}

function euler(r) { // Ry * Rx * Rz
  if (!r) return [1, 0, 0, 0, 1, 0, 0, 0, 1];
  const [x, y, z] = r, cx = Math.cos(x), sx = Math.sin(x), cy = Math.cos(y), sy = Math.sin(y), cz = Math.cos(z), sz = Math.sin(z);
  return [cy * cz + sy * sx * sz, -cy * sz + sy * sx * cz, sy * cx, cx * sz, cx * cz, -sx, -sy * cz + cy * sx * sz, sy * sz + cy * sx * cz, cy * cx];
}
function mul(A, B) {
  const o = [];
  for (let r = 0; r < 3; r++) for (let c = 0; c < 4; c++)
    o.push(A[r * 4] * B[c] + A[r * 4 + 1] * B[4 + c] + A[r * 4 + 2] * B[8 + c] + (c === 3 ? A[r * 4 + 3] : 0));
  return o;
}

// ---- MediaPipe Face Landmarker -> GNM -------------------------------------------------
const PAIRED = { // X = lato
  browDown: ['brow_lowerer_X'], browOuterUp: ['outer_brow_raiser_X'], cheekSquint: ['cheek_raiser_X'],
  eyeBlink: ['eyes_closed_X'], eyeSquint: ['lid_tightener_X'], eyeWide: ['upper_lid_raiser_X'],
  eyeLookUp: ['eyes_look_up_X'], eyeLookDown: ['eyes_look_down_X'],
  mouthDimple: ['dimpler_X'], mouthFrown: ['lip_corner_depressor_X'], mouthLowerDown: ['lower_lip_depressor_X'],
  mouthPress: ['lip_pressor_X'], mouthSmile: ['lip_corner_puller_X'], mouthStretch: ['lip_stretcher_X'],
  mouthUpperUp: ['upper_lip_raiser_X'], noseSneer: ['nose_wrinkler_X'],
};
const SINGLE = {
  browInnerUp: ['inner_brow_raiser_l', 'inner_brow_raiser_r'], cheekPuff: ['cheek_puff_l', 'cheek_puff_r'],
  jawOpen: ['jaw_drop'], jawForward: ['jaw_thrust'], mouthClose: ['lips_toward'],
  mouthFunnel: ['lip_funneler_lb', 'lip_funneler_lt', 'lip_funneler_rb', 'lip_funneler_rt'],
  mouthPucker: ['lip_pucker_l', 'lip_pucker_r'], mouthRollLower: ['lip_suck_lb', 'lip_suck_rb'],
  mouthRollUpper: ['lip_suck_lt', 'lip_suck_rt'], mouthShrugLower: ['chin_raiser_b'], mouthShrugUpper: ['chin_raiser_t'],
};

/**
 * scores: { categoryName: score } da faceBlendshapes[0].categories.
 * mirror=true: effetto specchio (scambia destra e sinistra). In quel caso va negato anche
 * yaw e roll della testa ricavati dalla matrice di MediaPipe.
 */
export function fromMediaPipe(scores, mirror = true) {
  const e = {}, g = k => scores[k] || 0;
  for (const k in SINGLE) for (const n of SINGLE[k]) e[n] = g(k);
  for (const [S, l] of [['Left', 'l'], ['Right', 'r']]) {
    const side = mirror ? (l === 'l' ? 'r' : 'l') : l;
    for (const k in PAIRED) for (const n of PAIRED[k]) e[n.replace('X', side)] = g(k + S);
  }
  const A = mirror ? 'Right' : 'Left', B = mirror ? 'Left' : 'Right';
  e.jaw_sideways_left = g('jaw' + A); e.jaw_sideways_right = g('jaw' + B);
  e.mouth_left = g('mouth' + A); e.mouth_right = g('mouth' + B);
  // Out = verso l'esterno del volto, In = verso il naso
  e.eyes_look_left_l = g('eyeLookOut' + A); e.eyes_look_right_l = g('eyeLookIn' + A);
  e.eyes_look_right_r = g('eyeLookOut' + B); e.eyes_look_left_r = g('eyeLookIn' + B);
  // Le palpebre seguono le espressioni; il bulbo ruota con i giunti.
  const eye = s => [0.45 * (e['eyes_look_down_' + s] - e['eyes_look_up_' + s]), 0.55 * (e['eyes_look_left_' + s] - e['eyes_look_right_' + s]), 0];
  return { expression: e, leftEye: eye('l'), rightEye: eye('r') };
}
