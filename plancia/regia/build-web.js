'use strict';
// Regia per il sito web: index.html e i font in una cartella da pubblicare cosi' com'e', es.
// /avtools/regia/private/. Niente bridge e niente motore: la pagina se ne accorge da sola (chiede
// /api/video/library) e lavora coi file locali, i set su disco e i generatori nel browser.
//   node plancia/regia/build-web.js [cartella di uscita]   (predefinita: dist/avtools/regia/private)
//
// Dalla v56 i Tessuti sono gia' dentro la pagina (blocco "tesdata", compressi): non si incorpora piu'
// niente. Resta il controllo sulle righe: il filtro HTML dell'hosting mozza quelle oltre 1 MiB, e
// tesdata e' una riga sola.
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');

const LIMITE_RIGA = 1048576;    // il buffer per riga del filtro dell'hosting

// i Tessuti dentro la pagina e la riga piu' lunga; errore se la pagina non puo' andare sul sito
function controlla(html) {
  const m = html.match(/<script type="application\/json" id="tesdata">([^<]*)<\/script>/);
  if (!m) throw new Error('non trovo il blocco tesdata coi Tessuti');
  const tessuti = Object.entries(JSON.parse(m[1])).map(([k, v]) => {
    const t = zlib.gunzipSync(Buffer.from(v, 'base64')).toString('utf8');
    if (!t.includes('__TES=') && !t.includes('BAKED')) throw new Error(`${k}: manca l'aggancio __TES`);
    return [k, Buffer.byteLength(t)];
  });
  const max = Math.max(...html.split('\n').map(l => Buffer.byteLength(l)));
  if (max > LIMITE_RIGA) throw new Error(`una riga di ${max} byte supera il limite di ${LIMITE_RIGA} del filtro dell'hosting`);
  return { tessuti, max };
}

if (require.main === module) {
  const here = __dirname;
  const out = path.resolve(process.argv[2] || path.join(here, '..', '..', 'dist', 'avtools', 'regia', 'private'));
  const html = fs.readFileSync(path.join(here, 'index.html'), 'utf8');
  let r;
  try { r = controlla(html); } catch (e) { console.error('build-web: ' + e.message); process.exit(1); }
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(path.join(out, 'fonts'), { recursive: true });
  fs.writeFileSync(path.join(out, 'regia.html'), html);
  for (const n of fs.readdirSync(path.join(here, 'fonts'))) fs.copyFileSync(path.join(here, 'fonts', n), path.join(out, 'fonts', n));
  console.log(`Regia web in ${out}: regia.html ${(Buffer.byteLength(html) / 1e6).toFixed(2)} MB con ${r.tessuti.length} Tessuti, fonts/`);
  console.log(`  riga piu' lunga: ${r.max} byte (limite ${LIMITE_RIGA})`);
}

module.exports = { controlla };
