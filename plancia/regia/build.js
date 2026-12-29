'use strict';
// Regia web (docs/regia.md "Sorgenti"): index.html si costruisce da src/, cosi' la v66 di Nicola resta
// riconoscibile e la prossima versione si unisce senza toccare lo strato Gaia.
//   src/regia.html     la pagina di Nicola con i piccoli agganci di Gaia e i segnaposto /*@gaia nome*/
//   src/gaia.css       i blocchi CSS di Gaia, sezioni "/*@@ nome */"
//   src/gaia.js        i blocchi JS di Gaia (cartella video, NDI, motore, orologio, Tessuto,
//                      nomi dei set di prima), sezioni "//@@ nome"
//   src/v66-arrivata.html  la v66 com'e' arrivata dal Mac (29/12, gia' con gli innesti Gaia): la base per il
//                      merge a tre vie della prossima
// Ogni segnaposto (una riga intera) diventa la sua sezione, testo per testo: index.html resta un
// file solo (serve al player esportato, che copia la pagina, e al sito).
//   node regia/build.js           scrive index.html
//   node regia/build.js --check   esce con 1 se index.html non e' quello di src/
const fs = require('fs');
const path = require('path');

const SRC = path.join(__dirname, 'src');
const OUT = path.join(__dirname, 'index.html');

function sections(file, head) {
  const out = new Map();
  let name = null;
  for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
    const m = line.match(head);
    if (m) { name = m[1]; if (out.has(name)) throw new Error(`${path.basename(file)}: sezione ${name} doppia`); out.set(name, []); continue; }
    if (name) out.get(name).push(line);
  }
  // l'ultima riga vuota di ogni sezione e' solo il separatore tra sezioni
  for (const [k, v] of out) { if (v.length && v[v.length - 1] === '') v.pop(); out.set(k, v.join('\n')); }
  return out;
}

function build() {
  const parts = new Map([
    ...sections(path.join(SRC, 'gaia.css'), /^\/\*@@ ([\w-]+) \*\/$/),
    ...sections(path.join(SRC, 'gaia.js'), /^\/\/@@ ([\w-]+)$/),
  ]);
  const used = new Set();
  const html = fs.readFileSync(path.join(SRC, 'regia.html'), 'utf8').split('\n').map(line => {
    const m = line.match(/^\s*\/\*@gaia ([\w-]+)\*\/\s*$/);
    if (!m) return line;
    if (!parts.has(m[1])) throw new Error(`segnaposto senza sezione: ${m[1]}`);
    used.add(m[1]);
    return parts.get(m[1]);
  }).join('\n');
  const unused = [...parts.keys()].filter(k => !used.has(k));
  if (unused.length) throw new Error(`sezioni mai usate: ${unused.join(', ')}`);
  return html;
}

if (require.main === module) {
  const html = build();
  const norm = s => s.replace(/\r\n/g, '\n');
  if (process.argv.includes('--check')) {
    const ok = fs.existsSync(OUT) && norm(fs.readFileSync(OUT, 'utf8')) === norm(html);
    console.log(ok ? 'regia/index.html aggiornata' : 'regia/index.html diversa da src/: node regia/build.js');
    process.exit(ok ? 0 : 1);
  }
  fs.writeFileSync(OUT, html);
  console.log(`regia/index.html (${(html.length / 1024).toFixed(0)} KB) da src/`);
}
module.exports = { build };
