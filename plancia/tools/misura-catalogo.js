'use strict';
// Misura i look della Regia per il catalogo di Gaia (docs/catalogo-gaia.md): li disegna il motore video fuori
// schermo (test `catalogo_misura`), niente finestre ne' uscite. Scrive catalogo/misure.json e catalogo/img/.
//   node tools/misura-catalogo.js [cartella con misure gia' fatte]
// Circa 7 minuti sulla touring, a PC libero e col motore video dello show spento. CAT_SCHEDA = nome del PC che misura.
const fs = require('fs'), os = require('os'), path = require('path');
const { spawnSync } = require('child_process');
const CAT = path.join(__dirname, '..', 'catalogo'), RADICE = path.join(__dirname, '..', '..');
const looks = JSON.parse(fs.readFileSync(path.join(CAT, 'regia.json'), 'utf8')).look, PASSO = 50;
let dir = process.argv[2];
if (!dir) {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'catalogo-'));
  for (let da = 0; da < looks.length; da += PASSO) {
    console.log(`look ${da + 1}-${Math.min(looks.length, da + PASSO)} di ${looks.length}`);
    const r = spawnSync('cargo', ['test', '--release', '-p', 'gaia-video', 'catalogo_misura', '--', '--ignored'], { cwd: RADICE, stdio: ['ignore', 'ignore', 'inherit'], env: { ...process.env, CAT_DA: String(da), CAT_N: String(PASSO), CAT_OUT: dir } });
    if (r.status) { console.error('misura non riuscita'); process.exit(1); }
  }
}
const m = {};
for (const f of fs.readdirSync(dir).filter(f => /^misure-\d+\.json$/.test(f)).sort()) Object.assign(m, JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')));
const img = path.join(CAT, 'img'); fs.rmSync(img, { recursive: true, force: true }); fs.mkdirSync(img, { recursive: true });
const righe = [];
for (const l of looks) {
  if (!m[l.id]) { console.log('senza misura:', l.id); continue; }
  righe.push(`${JSON.stringify(l.id)}: ${JSON.stringify(m[l.id])}`);
  const f = l.id.replace('/', '--') + '.jpg'; fs.copyFileSync(path.join(dir, f), path.join(img, f));
}
fs.writeFileSync(path.join(CAT, 'misure.json'), `{\n"v": 1,\n"scheda": ${JSON.stringify(process.env.CAT_SCHEDA || 'touring')},\n"look": {\n${righe.join(',\n')}\n}\n}\n`);
console.log(`${righe.length} look misurati`);
