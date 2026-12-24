'use strict';
// Regia per il sito web (23/12/2026): copia la Regia e i generatori-pagina in una cartella da
// pubblicare cosi' com'e', es. /avtools/regia/private/. Niente bridge e niente motore: la pagina se
// ne accorge da sola (chiede /api/video/library) e lavora coi file locali, i set salvati su disco e i
// generatori che girano nel browser (le pagine in gen/, elencate in PAGEGEN).
//   node plancia/regia/build-web.js [cartella di uscita]   (predefinita: dist/avtools/regia/private)
//
// 24/12/2026: come tools/regia-assembla.php di Mauro (TD4Gaia docs/REGIA.md), i generatori vanno
// anche DENTRO regia.html, in base64 a righe da 120 caratteri, subito dopo <body>:
//  - da cartella locale Chrome da' a ogni file un'origine opaca e contentDocument di un iframe con
//    src torna null (canale nero, nessun errore); con srcdoc l'iframe eredita l'origine della Regia;
//  - il filtro HTML dell'hosting mozza le righe oltre 1 MiB, il base64 a righe corte no;
//  - dopo <body> e non in fondo: i primi fotogrammi girano mentre la pagina si sta ancora leggendo.
// gen/ si copia lo stesso: se i blocchi mancano la Regia ripiega su src (da server funziona).
// La Regia della Plancia (index.html servita dal bridge) resta senza blocchi: li' basta src.
const fs = require('fs');
const path = require('path');

const RIGA = 120;               // caratteri di base64 per riga
const LIMITE_RIGA = 1048576;    // il buffer per riga del filtro dell'hosting

function muori(m) { console.error('build-web: ' + m); process.exit(1); }

// index.html -> regia.html coi generatori incorporati (pura, per i test)
function assembla(html, leggiGen) {
  if (html.includes('pgSorgente') || html.includes('id="gen-')) throw new Error('la pagina sembra gia\' assemblata');
  const m = html.match(/const PAGEGEN=\{[^;]*\};/);
  if (!m) throw new Error('non trovo la dichiarazione di PAGEGEN');
  const ancoraPagegen = m[0];
  const ancoraSrc = 'f.src=PAGEGEN[key];';
  const ancoraCache = 'r.pgKey=key;return r.pg}';
  for (const [a, nome] of [[ancoraPagegen, 'la riga PAGEGEN'], [ancoraSrc, "l'assegnazione f.src=PAGEGEN[key]"], [ancoraCache, 'la cache del generatore in pgEnsure']]) {
    const n = html.split(a).length - 1;
    if (n !== 1) throw new Error(`${nome} compare ${n} volte invece di 1: va riletto pgEnsure`);
  }
  const chiavi = [...ancoraPagegen.matchAll(/(\w+):'[^']*'/g)].map(x => x[1]);
  const eol = html.includes('\r\n') ? '\r\n' : '\n';
  const conti = {};
  let blocchi = '';
  for (const k of chiavi) {
    const g = leggiGen(k);
    if (g == null) throw new Error(`manca il generatore gen/${k}.html`);
    const b64 = Buffer.from(g).toString('base64').replace(new RegExp(`.{1,${RIGA}}`, 'g'), s => s + eol);
    blocchi += `<script type="text/plain" id="gen-${k}">${eol}${b64}</` + `script>${eol}`;
    conti[k] = [Buffer.byteLength(g), b64.length];
  }
  const lettore = [
    '',
    "/* I generatori stanno incorporati all'inizio di questa pagina (blocchi <script type=\"text/plain\"",
    "   id=\"gen-*\">, base64 a righe corte): da cartella locale un iframe con src non si puo' leggere,",
    "   con srcdoc eredita l'origine della Regia. Montato da plancia/regia/build-web.js. */",
    'function pgSorgente(k){',
    "  const e=document.getElementById('gen-'+k);",
    '  if(!e)return null;',
    '  try{',
    "    const b=atob(e.textContent.replace(/\\s+/g,''));",
    '    const u=new Uint8Array(b.length);',
    '    for(let i=0;i<b.length;i++)u[i]=b.charCodeAt(i);',
    "    return new TextDecoder('utf-8').decode(u);",
    '  }catch(err){ return null }',
    '}',
  ].join(eol);
  html = html.replace(ancoraCache, () => "r.pgKey=(inc||document.readyState!=='loading')?key:null;return r.pg}");
  html = html.replace(ancoraPagegen, () => ancoraPagegen + lettore);
  html = html.replace(ancoraSrc, () => 'const inc=pgSorgente(key);if(inc){f.srcdoc=inc}else{f.src=PAGEGEN[key]}');
  const b = html.search(/<body/i);
  if (b < 0) throw new Error('la pagina non ha un tag <body>');
  const apre = html.indexOf('>', b) + 1;
  html = html.slice(0, apre) + `${eol}<!-- generatori di pagina incorporati: vedi plancia/regia/build-web.js -->${eol}` + blocchi + html.slice(apre);
  const max = Math.max(...html.split('\n').map(l => Buffer.byteLength(l)));
  if (max > LIMITE_RIGA) throw new Error(`una riga di ${max} byte supera il limite di ${LIMITE_RIGA} del filtro dell'hosting`);
  return { html, conti, max };
}

if (require.main === module) {
  const here = __dirname;
  const out = path.resolve(process.argv[2] || path.join(here, '..', '..', 'dist', 'avtools', 'regia', 'private'));
  const genDir = path.join(here, 'gen');
  let r;
  try {
    r = assembla(fs.readFileSync(path.join(here, 'index.html'), 'utf8'), k => {
      const f = path.join(genDir, k + '.html');
      return fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : null;
    });
  } catch (e) { muori(e.message); }
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  const copyDir = (a, b) => { fs.mkdirSync(b, { recursive: true }); for (const n of fs.readdirSync(a)) { const s = path.join(a, n), d = path.join(b, n); fs.statSync(s).isDirectory() ? copyDir(s, d) : fs.copyFileSync(s, d); } };
  fs.writeFileSync(path.join(out, 'regia.html'), r.html);
  copyDir(path.join(here, 'fonts'), path.join(out, 'fonts'));
  copyDir(genDir, path.join(out, 'gen'));
  const size = d => fs.readdirSync(d).reduce((a, n) => { const p = path.join(d, n); return a + (fs.statSync(p).isDirectory() ? size(p) : fs.statSync(p).size); }, 0);
  console.log(`Regia web in ${out} (${(size(out) / 1e6).toFixed(1)} MB): regia.html ${(fs.statSync(path.join(out, 'regia.html')).size / 1e6).toFixed(2)} MB, fonts/, gen/`);
  for (const [k, [a, b]] of Object.entries(r.conti)) console.log(`  gen/${k.padEnd(8)} ${String(a).padStart(7)} byte -> ${b} in base64`);
  console.log(`  riga piu' lunga: ${r.max} byte (limite ${LIMITE_RIGA})`);
}

module.exports = { assembla };
