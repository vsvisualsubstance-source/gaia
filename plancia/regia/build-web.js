'use strict';
// Regia per il sito web (23/12/2026): copia la Regia e i generatori-pagina in una cartella da
// pubblicare cosi' com'e', es. /avtools/regia/private/. Niente bridge e niente motore: la pagina se
// ne accorge da sola (chiede /api/video/library) e lavora coi file locali, i set salvati su disco e i
// generatori che girano nel browser (Tessuto, Corde cinetiche, Creste).
//   node plancia/regia/build-web.js [cartella di uscita]   (predefinita: dist/avtools/regia/private)
const fs = require('fs');
const path = require('path');

const here = __dirname;
const out = path.resolve(process.argv[2] || path.join(here, '..', '..', 'dist', 'avtools', 'regia', 'private'));
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
const copyDir = (a, b) => { fs.mkdirSync(b, { recursive: true }); for (const n of fs.readdirSync(a)) { const s = path.join(a, n), d = path.join(b, n); fs.statSync(s).isDirectory() ? copyDir(s, d) : fs.copyFileSync(s, d); } };
fs.copyFileSync(path.join(here, 'index.html'), path.join(out, 'regia.html'));
copyDir(path.join(here, 'fonts'), path.join(out, 'fonts'));
copyDir(path.join(here, 'gen'), path.join(out, 'gen'));
const size = d => fs.readdirSync(d).reduce((a, n) => { const p = path.join(d, n); return a + (fs.statSync(p).isDirectory() ? size(p) : fs.statSync(p).size); }, 0);
console.log(`Regia web in ${out} (${(size(out) / 1e6).toFixed(1)} MB): regia.html, fonts/, gen/ (${fs.readdirSync(path.join(out, 'gen')).join(', ')})`);
