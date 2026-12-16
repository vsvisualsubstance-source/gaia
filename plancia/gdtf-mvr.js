/* ---------- GDTF e MVR (standard aperti DIN SPEC 15800 / 15801) ---------- */
// GDTF  file .gdtf = zip con description.xml: canali, modi DMX, ruote, fisica
//       di un modello di luce. Qui diventa uno o piu' modelli di DMX Master
//       (uno per modo DMX), come quelli di Open Fixture Library e DDF.
// MVR   file .mvr = zip con GeneralSceneDescription.xml (+ i .gdtf usati):
//       il rig di uno show, cioe' luci con posizione, patch e modello.
//       Lettura per importare il rig nel palco, scrittura per esportarlo
//       verso Vectorworks, grandMA3, Capture, Depence ecc.
// Nessuna dipendenza: zip letto e scritto qui (store / deflate di zlib).
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const crypto = require('crypto');
const { parseXml, find, findAll, finish, roleFromName } = require('./fixture-lib');

/* ---- zip ---- */
function unzip(buf) {
  if (!Buffer.isBuffer(buf) || buf.length < 22) throw new Error('file zip non valido');
  let eocd = -1;
  for (let i = buf.length - 22; i >= Math.max(0, buf.length - 22 - 65535); i--) if (buf.readUInt32LE(i) === 0x06054b50) { eocd = i; break; }
  if (eocd < 0) throw new Error('file zip non valido (manca la directory centrale)');
  const count = buf.readUInt16LE(eocd + 10), files = new Map();
  let p = buf.readUInt32LE(eocd + 16);
  for (let k = 0; k < count; k++) {
    if (p + 46 > buf.length || buf.readUInt32LE(p) !== 0x02014b50) throw new Error('directory zip rovinata');
    const method = buf.readUInt16LE(p + 10), csize = buf.readUInt32LE(p + 20), nlen = buf.readUInt16LE(p + 28), xlen = buf.readUInt16LE(p + 30), clen = buf.readUInt16LE(p + 32);
    const local = buf.readUInt32LE(p + 42), name = buf.toString('utf8', p + 46, p + 46 + nlen).replace(/\\/g, '/');
    p += 46 + nlen + xlen + clen;
    if (name.endsWith('/')) continue;
    if (buf.readUInt32LE(local) !== 0x04034b50) throw new Error(`zip rovinato in ${name}`);
    const start = local + 30 + buf.readUInt16LE(local + 26) + buf.readUInt16LE(local + 28);
    const raw = buf.subarray(start, start + csize);
    files.set(name, { method, read: () => method === 0 ? Buffer.from(raw) : method === 8 ? zlib.inflateRawSync(raw) : null });
  }
  return {
    names: [...files.keys()],
    // nome esatto, poi senza maiuscole e senza cartelle (alcuni esportatori le mettono)
    get(name) {
      const want = String(name).replace(/\\/g, '/');
      let f = files.get(want);
      if (!f) { const lo = want.toLowerCase(), base = lo.split('/').pop(); for (const [n, v] of files) if (n.toLowerCase() === lo || n.toLowerCase().split('/').pop() === base) { f = v; break; } }
      if (!f) return null;
      const out = f.read(); if (!out) throw new Error(`compressione zip non supportata (${f.method}) in ${name}`);
      return out;
    },
  };
}
const CRC = (() => { const t = new Int32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t[n] = c; } return t; })();
function crc32(b) { let c = -1; for (let i = 0; i < b.length; i++) c = CRC[(c ^ b[i]) & 255] ^ (c >>> 8); return (c ^ -1) >>> 0; }
// [{name, data}] -> zip; xml compressi, il resto (gdtf, gia' zip) memorizzato
function zip(entries) {
  const locals = [], cds = []; let off = 0;
  for (const e of entries) {
    const data = Buffer.isBuffer(e.data) ? e.data : Buffer.from(String(e.data), 'utf8'), name = Buffer.from(e.name, 'utf8');
    const deflate = /\.xml$/i.test(e.name), body = deflate ? zlib.deflateRawSync(data) : data, crc = crc32(data);
    const h = Buffer.alloc(30); h.writeUInt32LE(0x04034b50, 0); h.writeUInt16LE(20, 4); h.writeUInt16LE(0x0800, 6); h.writeUInt16LE(deflate ? 8 : 0, 8);
    h.writeUInt16LE(0, 10); h.writeUInt16LE(0x21, 12); h.writeUInt32LE(crc, 14); h.writeUInt32LE(body.length, 18); h.writeUInt32LE(data.length, 22); h.writeUInt16LE(name.length, 26);
    const c = Buffer.alloc(46); c.writeUInt32LE(0x02014b50, 0); c.writeUInt16LE(20, 4); c.writeUInt16LE(20, 6); c.writeUInt16LE(0x0800, 8); c.writeUInt16LE(deflate ? 8 : 0, 10);
    c.writeUInt16LE(0, 12); c.writeUInt16LE(0x21, 14); c.writeUInt32LE(crc, 16); c.writeUInt32LE(body.length, 20); c.writeUInt32LE(data.length, 24); c.writeUInt16LE(name.length, 28); c.writeUInt32LE(off, 42);
    locals.push(h, name, body); cds.push(c, name); off += 30 + name.length + body.length;
  }
  const cd = Buffer.concat(cds), end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(entries.length, 8); end.writeUInt16LE(entries.length, 10); end.writeUInt32LE(cd.length, 12); end.writeUInt32LE(off, 16);
  return Buffer.concat([...locals, cd, end]);
}

/* ---- GDTF ---- */
// attributo GDTF -> ruolo di DMX Master
const ATTR_ROLE = {
  dimmer: 'dimmer', pan: 'pan', tilt: 'tilt', positionmspeed: 'speed', pantiltspeed: 'speed', mspeed: 'speed',
  coloradd_r: 'red', coloradd_g: 'green', coloradd_b: 'blue', coloradd_w: 'white', coloradd_a: 'amber', coloradd_uv: 'uv', coloradd_l: 'lime', coloradd_ww: 'warm_white', coloradd_cw: 'cool_white',
  colorrgb_red: 'red', colorrgb_green: 'green', colorrgb_blue: 'blue', colorsub_c: 'cyan', colorsub_m: 'magenta', colorsub_y: 'yellow', colorsub_r: 'red', colorsub_g: 'green', colorsub_b: 'blue',
  color1: 'color', gobo1: 'gobo', gobo1pos: 'gobo_rotation', gobo1posrotate: 'gobo_rotation', gobo2: 'gobo_2', color2: 'color_2',
  shutter1: 'shutter', shutter1strobe: 'shutter', strobe: 'shutter', zoom: 'zoom', focus1: 'focus', iris: 'iris', prism1: 'prism', prism1posrotate: 'prism_rotation', frost1: 'frost', cto: 'cto', ctc: 'cto', lampcontrol: 'lamp', control1: 'control',
};
const attrRole = a => ATTR_ROLE[String(a || '').toLowerCase()] || roleFromName(a);
// "v/n" (n byte) -> valore a 8 bit; senza "/" e' gia' a 8 bit
function dmx8(v) {
  const m = /^\s*(\d+)\s*(?:\/\s*(\d+)\s*s?)?\s*$/.exec(String(v ?? '')); if (!m) return null;
  const n = +(m[2] || 1), x = Math.floor(+m[1] / Math.pow(256, n - 1)); return Math.min(255, x);
}
// CIE xyY (GDTF) -> rgb 0..1 normalizzato sul massimo
function xyYToRgb(s) {
  const [x, y] = String(s || '').split(',').map(Number); if (!(y > 0) || !Number.isFinite(x)) return null;
  const X = x / y, Z = (1 - x - y) / y;
  let r = 3.2406 * X - 1.5372 - 0.4986 * Z, g = -0.9689 * X + 1.8758 + 0.0415 * Z, b = 0.0557 * X - 0.2040 + 1.0570 * Z;
  [r, g, b] = [r, g, b].map(c => Math.max(0, c)); const mx = Math.max(r, g, b); if (!(mx > 0)) return null;
  return [r, g, b].map(c => { c /= mx; c = c <= 0.0031308 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055; return +Math.min(1, c).toFixed(3); });
}
const kids = (el, tag) => el ? el.children.filter(c => c.tag === tag) : [];
const at = (el, k) => el?.attrs[k] ?? el?.attrs[k.toLowerCase()];

function gdtfToModels(xml, extra = {}) {
  const doc = parseXml(String(xml)), ft = find(doc, 'fixturetype');
  if (!ft) throw new Error('description.xml senza FixtureType: non e\' un GDTF');
  const vendor = (at(ft, 'Manufacturer') || '').trim() || 'GDTF', name = (at(ft, 'Name') || at(ft, 'LongName') || at(ft, 'ShortName') || '').trim() || 'Fixture';
  const wheels = {};
  for (const w of findAll(find(ft, 'wheels') || ft, 'wheel')) wheels[at(w, 'Name')] = kids(w, 'slot');
  // geometrie riferite (pixel di barre e matrici): GeometryReference con i Break
  const refs = {};
  for (const r of findAll(find(ft, 'geometries') || ft, 'geometryreference')) {
    const g = at(r, 'Geometry'); if (!g) continue;
    const brk = kids(r, 'break')[0]; (refs[g] = refs[g] || []).push({ name: at(r, 'Name'), offset: +(at(brk, 'DMXOffset') || 1) });
  }
  const modes = [];
  for (const mode of findAll(find(ft, 'dmxmodes') || ft, 'dmxmode')) {
    const slots = []; let skipped = 0;
    const put = (i, role, ch) => { if (i >= 0 && i < 512 && !slots[i]) slots[i] = { role, ch }; };
    for (const ch of findAll(mode, 'dmxchannel')) {
      const offs = String(at(ch, 'Offset') || '').split(',').map(s => +s.trim()).filter(n => Number.isInteger(n) && n > 0);
      if (!offs.length) continue; // canale virtuale
      const brk = at(ch, 'DMXBreak'); if (brk && brk !== '1' && brk !== 'Overwrite') { skipped++; continue; }
      const lc = kids(ch, 'logicalchannel')[0], role = attrRole(at(lc, 'Attribute') || at(kids(lc, 'channelfunction')[0], 'Attribute'));
      const geo = at(ch, 'Geometry'), copies = refs[geo] ? refs[geo] : [{ offset: 1, name: '' }];
      copies.forEach((c, k) => {
        const tag = k ? `_${k + 1}` : '';
        offs.forEach((o, j) => put(o - 1 + c.offset - 1, j === 0 ? role + tag : `${role}${tag}_fine${j > 1 ? j : ''}`, j === 0 && k === 0 ? ch : null));
      });
    }
    const n = slots.length; if (!n) continue;
    const channels = Array.from({ length: n }, (_, i) => slots[i]?.role || `ch_${i + 1}`);
    const defaults = {}, colors = [], gobos = []; let pan_range = 0, tilt_range = 0, lampSpec = null;
    slots.forEach((s, i) => {
      if (!s?.ch) return;
      const ch = s.ch, fns = findAll(ch, 'channelfunction');
      const init = String(at(ch, 'InitialFunction') || '').split('.').pop();
      const f0 = fns.find(f => at(f, 'Name') === init) || fns[0];
      const d = dmx8(at(f0, 'Default') ?? at(ch, 'Default')); if (d != null) defaults[i] = d;
      if (s.role === 'pan' || s.role === 'tilt') {
        const f = fns.find(x => /^(pan|tilt)$/i.test(at(x, 'Attribute') || '')) || f0;
        const span = Math.abs(+at(f, 'PhysicalTo') - +at(f, 'PhysicalFrom'));
        if (span > 0 && span <= 1080) { if (s.role === 'pan') pan_range = Math.round(span); else tilt_range = Math.round(span); }
      }
      if (s.role === 'shutter') {
        const sets = fns.flatMap(f => kids(f, 'channelset').map(cs => ({ cs, f })));
        const o = sets.find(x => /open/i.test(at(x.cs, 'Name') || '')) || fns.filter(f => /open/i.test(at(f, 'Name') || '')).map(f => ({ cs: f, f }))[0];
        const v = o && dmx8(at(o.cs, 'DMXFrom') ?? at(o.f, 'DMXFrom')); if (v != null) defaults[i] = v;
      }
      if (s.role === 'color' || s.role === 'gobo') {
        for (const f of fns) {
          const wheel = wheels[at(f, 'Wheel')]; if (!wheel) continue;
          for (const cs of kids(f, 'channelset')) {
            const idx = +at(cs, 'WheelSlotIndex'); const slot = wheel[idx - 1]; if (!slot) continue;
            const v = dmx8(at(cs, 'DMXFrom') ?? at(f, 'DMXFrom')); if (v == null) continue;
            const sn = (at(slot, 'Name') || at(cs, 'Name') || '').trim(), open = /^open$/i.test(sn);
            if (s.role === 'color') { const rgb = open ? [1, 1, 1] : xyYToRgb(at(slot, 'Color')); const o = { name: open ? 'White' : sn || `Colore ${idx}`, value: v }; if (rgb) o.rgb = rgb; colors.push(o); }
            else gobos.push({ name: open ? 'Open' : sn || `Gobo ${idx}`, value: v });
          }
        }
      }
      if (s.role === 'lamp' && !lampSpec) {
        const sets = fns.flatMap(f => kids(f, 'channelset').map(cs => ({ cs, f }))), pick = re => sets.find(x => re.test(at(x.cs, 'Name') || ''));
        const on = pick(/lamp\s*on/i), off = pick(/lamp\s*off/i);
        if (on && off) lampSpec = { ch: i, on: dmx8(at(on.cs, 'DMXFrom') ?? at(on.f, 'DMXFrom')), off: dmx8(at(off.cs, 'DMXFrom') ?? at(off.f, 'DMXFrom')) };
      }
    });
    modes.push({ mode: (at(mode, 'Name') || '').trim(), channels, defaults, colors, gobos, pan_range, tilt_range, lampSpec, skipped });
  }
  if (!modes.length) throw new Error('nessun modo DMX nel GDTF');
  const out = finish(vendor, name, modes, { source: 'gdtf', notes: `GDTF ${vendor} ${name} — verificare sul manuale`, ...extra });
  out.forEach((m, i) => { m.gdtfMode = modes[i].mode; if (modes[i].skipped) m.notes += ` · ${modes[i].skipped} canali su altri break DMX non importati`; });
  return out;
}
// file .gdtf (zip) -> {vendor, name, models}
function readGdtf(buf, extra = {}) {
  const z = unzip(buf), xml = z.get('description.xml');
  if (!xml) throw new Error('il file non contiene description.xml: non e\' un GDTF');
  const models = gdtfToModels(xml.toString('utf8'), extra);
  return { vendor: models[0].manufacturer, name: models[0].model.replace(/\s+\d+ch.*$/, ''), models };
}

/* ---- MVR ---- */
// "{u}{v}{w}{o}" -> {u,v,w,o}; o in mm
function parseMatrix(s) {
  const v = [...String(s || '').matchAll(/\{([^}]*)\}/g)].map(m => m[1].split(',').map(Number));
  if (v.length !== 4 || v.some(a => a.length !== 3 || a.some(n => !Number.isFinite(n)))) return null;
  return { u: v[0], v: v[1], w: v[2], o: v[3] };
}
const IDENT = { u: [1, 0, 0], v: [0, 1, 0], w: [0, 0, 1], o: [0, 0, 0] };
const apply = (P, p) => [0, 1, 2].map(i => P.u[i] * p[0] + P.v[i] * p[1] + P.w[i] * p[2]);
const compose = (P, C) => ({ u: apply(P, C.u), v: apply(P, C.v), w: apply(P, C.w), o: apply(P, C.o).map((x, i) => x + P.o[i]) });
// indirizzo MVR: assoluto (513 = universo 2 canale 1) o "universo.canale"
function mvrAddress(s) {
  const t = String(s || '').trim(); let m = /^(\d+)\.(\d+)$/.exec(t);
  if (m) return { universe: +m[1], address: +m[2] };
  m = /^\d+$/.exec(t); if (!m) return null;
  const n = +t; if (n < 1) return null;
  return { universe: Math.floor((n - 1) / 512) + 1, address: (n - 1) % 512 + 1 };
}
// MVR -> {fixtures:[{name, uuid, fixtureId, gdtf, mode, universe, address, x, y, z, pan}], gdtf:{file: {models}|{error}}, other}
function readMvr(buf, opts = {}) {
  const z = unzip(buf), xml = z.get('GeneralSceneDescription.xml');
  if (!xml) throw new Error('il file non contiene GeneralSceneDescription.xml: non e\' un MVR');
  const doc = parseXml(xml.toString('utf8')), scene = find(doc, 'scene');
  if (!scene) throw new Error('MVR senza Scene');
  const fixtures = [], other = {};
  const walk = (el, P, layer) => {
    for (const c of el.children) {
      if (c.tag === 'layers' || c.tag === 'childlist') { walk(c, P, layer); continue; }
      const mx = parseMatrix(kids(c, 'matrix')[0]?.text) || IDENT, W = compose(P, mx);
      if (c.tag === 'layer') { walk(c, W, at(c, 'name') || layer); continue; }
      if (c.tag === 'groupobject') { walk(c, W, layer); continue; }
      if (c.tag === 'fixture') {
        const txt = t => (kids(c, t)[0]?.text || '').trim();
        const adr = kids(kids(c, 'addresses')[0], 'address')[0], a = mvrAddress(adr?.text);
        fixtures.push({
          name: (at(c, 'name') || '').trim(), uuid: at(c, 'uuid') || '', fixtureId: txt('fixtureid') || txt('fixtureidnumeric'),
          gdtf: txt('gdtfspec').replace(/^(.+?)(\.gdtf)?$/i, '$1.gdtf'), mode: txt('gdtfmode'), universe: a?.universe || 0, address: a?.address || 0, layer: layer || '',
          x: +(W.o[0] / 1000).toFixed(3), y: +(W.o[1] / 1000).toFixed(3), z: +(W.o[2] / 1000).toFixed(3),
          // rotazione attorno a z (gradi) dalla direzione dell'asse x locale
          rot: Math.round(Math.atan2(W.u[1], W.u[0]) * 180 / Math.PI),
        });
        continue;
      }
      if (['truss', 'sceneobject', 'videoscreen', 'projector', 'support', 'focuspoint'].includes(c.tag)) other[c.tag] = (other[c.tag] || 0) + 1;
      if (kids(c, 'childlist').length) walk(c, W, layer);
    }
  };
  walk(scene, IDENT, '');
  // modelli: dai .gdtf dentro l'MVR, poi dalla libreria locale (opts.lookup)
  const gdtf = {}, files = {};
  for (const spec of new Set(fixtures.map(f => f.gdtf).filter(Boolean))) {
    const file = spec;
    let raw = null, from = '';
    try { raw = z.get(file); if (raw) from = 'mvr'; } catch (e) { gdtf[spec] = { error: e.message }; continue; }
    if (!raw && opts.lookup) { raw = opts.lookup(file); if (raw) from = 'libreria'; }
    if (!raw) { gdtf[spec] = { missing: true }; continue; }
    try { gdtf[spec] = { from, ...readGdtf(raw, { gdtf: file }) }; files[file] = raw; } catch (e) { gdtf[spec] = { error: e.message }; }
  }
  // modello per fixture: il modo indicato, altrimenti il primo
  for (const f of fixtures) {
    const g = gdtf[f.gdtf]; if (!g?.models) continue;
    const m = g.models.find(x => x.gdtfMode === f.mode) || g.models.find(x => (x.gdtfMode || '').toLowerCase() === f.mode.toLowerCase()) || g.models[0];
    f.model = m.model; f.kind = m.kind; f.footprint = m.footprint;
  }
  return { fixtures, gdtf, other, files };
}

/* ---- export MVR ---- */
const esc = s => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const mm = n => (Math.round((+n || 0) * 1000 * 10) / 10).toString();
const uuidFrom = s => { const h = crypto.createHash('sha1').update(String(s)).digest('hex'); return `${h.slice(0, 8)}-${h.slice(8, 12)}-5${h.slice(13, 16)}-a${h.slice(17, 20)}-${h.slice(20, 32)}`.toUpperCase(); };
// fixtures: [{id, name, x, y, z, rot, universe, address, model, gdtf, gdtfMode}] in coordinate MVR (m, z in alto)
// files: {nome.gdtf: Buffer} da mettere dentro il pacchetto
function writeMvr({ name = 'Gaia', fixtures = [], files = {}, provider = 'Gaia', version = '' } = {}) {
  const rows = fixtures.map((f, i) => {
    const r = (+f.rot || 0) * Math.PI / 180, c = Math.cos(r).toFixed(6), s = Math.sin(r).toFixed(6);
    const abs = f.universe > 0 && f.address > 0 ? (f.universe - 1) * 512 + f.address : 0;
    const spec = f.gdtf || `${String(f.model || f.name || 'Fixture').replace(/[\\/:*?"<>|]+/g, '_')}.gdtf`;
    return `      <Fixture name="${esc(f.name)}" uuid="${uuidFrom('gaia-fixture:' + (f.id || i))}">
        <Matrix>{${c},${s},0}{${(-s).toFixed(6)},${c},0}{0,0,1}{${mm(f.x)},${mm(f.y)},${mm(f.z)}}</Matrix>
        <GDTFSpec>${esc(spec)}</GDTFSpec>
        <GDTFMode>${esc(f.gdtfMode || f.mode || '')}</GDTFMode>
        <Addresses>${abs ? `<Address break="0">${abs}</Address>` : ''}</Addresses>
        <FixtureID>${esc(f.fixtureId ?? i + 1)}</FixtureID>
        <FixtureIDNumeric>${Number.parseInt(f.fixtureId, 10) || i + 1}</FixtureIDNumeric>
        <UnitNumber>0</UnitNumber>
      </Fixture>`;
  });
  const xml = `<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<GeneralSceneDescription verMajor="1" verMinor="6" provider="${esc(provider)}" providerVersion="${esc(version)}">
  <UserData/>
  <Scene>
    <Layers>
      <Layer name="${esc(name)}" uuid="${uuidFrom('gaia-layer:' + name)}">
        <ChildList>
${rows.join('\n')}
        </ChildList>
      </Layer>
    </Layers>
  </Scene>
</GeneralSceneDescription>
`.replace('<ChildList>\n\n        </ChildList>', '<ChildList/>');
  return zip([{ name: 'GeneralSceneDescription.xml', data: xml }, ...Object.entries(files).map(([n, d]) => ({ name: n, data: d }))]);
}

/* ---- HTTP (bridge) ---- */
// POST /api/gdtf?name=x.gdtf   corpo = file      -> {vendor, name, models}
// POST /api/mvr                corpo = file      -> {fixtures, gdtf, other}
// POST /api/mvr/export         {name, fixtures}  -> file .mvr
// I .gdtf letti (anche dentro un MVR) restano in dir: un MVR che li cita
// senza includerli si apre lo stesso, e l'export li rimette dentro.
const MVR_MAX = 256 * 1024 * 1024;
function route({ dir, max = MVR_MAX }) {
  const file = n => { const b = path.basename(String(n || '').replace(/\\/g, '/')).replace(/[<>:"|?*\x00-\x1f]+/g, '_').trim(); return b && /\.gdtf$/i.test(b) && !/^\.+$/.test(b) ? path.join(dir, b) : null; };
  const read = n => { const f = file(n); try { return f ? fs.readFileSync(f) : null; } catch { return null; } };
  const save = (n, buf) => { const f = file(n); if (!f || !buf) return; try { fs.mkdirSync(dir, { recursive: true }); fs.writeFileSync(f, buf); } catch (e) { console.warn('[gdtf] salvataggio', n, e.message); } };
  return (req, res) => {
    const u = new URL(req.url, 'http://plancia');
    const reply = (code, obj) => { if (res.headersSent) return; res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }); res.end(JSON.stringify(obj)); };
    const parts = []; let size = 0, over = false;
    req.on('data', c => { if (over) return; size += c.length; if (size > max) { over = true; reply(413, { ok: false, error: `File oltre ${Math.round(max / 1048576)} MB.` }); req.destroy(); } else parts.push(c); });
    req.on('end', () => {
      if (over) return;
      const buf = Buffer.concat(parts);
      try {
        if (u.pathname === '/api/gdtf') {
          const name = path.basename(u.searchParams.get('name') || 'fixture.gdtf');
          const out = readGdtf(buf, { gdtf: name });
          save(name, buf);
          return reply(200, { ok: true, ...out });
        }
        if (u.pathname === '/api/mvr') {
          const out = readMvr(buf, { lookup: read });
          for (const g of Object.values(out.gdtf)) { const n = g.from === 'mvr' && g.models?.[0]?.gdtf; if (n) save(n, out.files[n]); }
          delete out.files;
          return reply(200, { ok: true, ...out });
        }
        let j; try { j = JSON.parse(buf.toString('utf8') || '{}'); } catch { return reply(400, { ok: false, error: 'JSON non valido' }); }
        const fixtures = (Array.isArray(j.fixtures) ? j.fixtures : []).filter(f => f && typeof f === 'object'), files = {};
        for (const f of fixtures) if (f.gdtf) { const n = path.basename(String(f.gdtf)); if (!files[n]) { const b = read(n); if (b) files[n] = b; } }
        const mvr = writeMvr({ name: String(j.name || 'Gaia'), fixtures, files, provider: 'Gaia Plancia', version: String(j.version || '') });
        const fname = (String(j.name || 'gaia').replace(/[^\w.-]+/g, '_') || 'gaia') + '.mvr';
        res.writeHead(200, { 'content-type': 'application/octet-stream', 'content-disposition': `attachment; filename="${fname}"`, 'content-length': mvr.length, 'cache-control': 'no-store', 'x-gdtf-embedded': String(Object.keys(files).length) });
        res.end(mvr);
      } catch (e) { reply(400, { ok: false, error: e.message }); }
    });
  };
}

module.exports = { unzip, zip, crc32, dmx8, xyYToRgb, gdtfToModels, readGdtf, parseMatrix, mvrAddress, readMvr, writeMvr, route };
