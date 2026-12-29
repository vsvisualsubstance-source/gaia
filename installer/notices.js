#!/usr/bin/env node
'use strict';
// LICENZE.txt del Setup di Gaia Show (9/12/2026): componenti di terze parti dentro l'installazione,
// con i loro testi di licenza. Lo lancia stage.ps1 dopo npm ci:
//   node installer/notices.js <repo> <stage>  ->  <stage>/LICENZE.txt
// Rust: le dipendenze normali (non build, non dev, niente proc-macro) degli exe del Setup, per
// Windows x64, dal Cargo.lock (cargo metadata --offline); i testi dai pacchetti in ~/.cargo.
// Node: tutto node_modules di plancia e host (gia' solo dipendenze di produzione).
// I testi uguali si scrivono una volta sola, con l'elenco dei pacchetti che li usano.

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const [repo, stage] = process.argv.slice(2);
if (!repo || !stage) { console.error('uso: node notices.js <repo> <stage>'); process.exit(2); }
// NOTICES=regia-standalone: il Setup della Regia Standalone (solo Regia e motore video, niente Node)
const SA = process.env.NOTICES === 'regia-standalone';
// NOTICES=gaia-audio: il Setup di Gaia Audio (Console Audio e motore audio, con Node)
const AU = process.env.NOTICES === 'gaia-audio';
const EXES = AU ? ['gaia-audio', 'gaia-console'] : SA ? ['gaia-video', 'gaia-regia'] : ['gaia-audio', 'gaia-video', 'gaia-show', 'gaia-console', 'gaia-regia', 'gaia-mcp'];
const LIC_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense)([-._].*)?$/i;

const read = f => fs.readFileSync(f, 'utf8').replace(/\r\n/g, '\n').trim();
function licenseTexts(dir) {
  const out = [];
  const scan = (d, depth) => {
    let names; try { names = fs.readdirSync(d, { withFileTypes: true }); } catch { return; }
    for (const e of names) {
      const p = path.join(d, e.name);
      if (e.isFile() && LIC_FILE.test(e.name)) out.push({ name: e.name, text: read(p) });
      else if (e.isDirectory() && depth === 0 && /^licen[cs]es$/i.test(e.name)) scan(p, 1);
    }
  };
  scan(dir, 0);
  return out;
}

// ── Rust ────────────────────────────────────────────────────────────────
function rustPackages() {
  const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--offline', '--locked',
    '--filter-platform', 'x86_64-pc-windows-msvc', '--manifest-path', path.join(repo, 'Cargo.toml')],
  { maxBuffer: 256 << 20, encoding: 'utf8' }));
  const members = new Set(meta.workspace_members);
  // quali pacchetti entrano davvero: cargo tree segue le feature attive (metadata elenca anche
  // le dipendenze opzionali spente, es. Skia di Slint)
  const tree = execFileSync('cargo', ['tree', '-e', 'normal', '--target', 'x86_64-pc-windows-msvc', '--offline', '--locked',
    '--manifest-path', path.join(repo, 'Cargo.toml'), ...EXES.flatMap(e => ['-p', e]), '--prefix', 'none', '--format', '{p}'],
  { maxBuffer: 64 << 20, encoding: 'utf8' });
  const used = new Set(tree.split(/\r?\n/).map(l => l.match(/^(\S+) v(\S+)/)).filter(Boolean).map(m => `${m[1]} ${m[2]}`));
  return meta.packages.filter(p => !members.has(p.id) && used.has(`${p.name} ${p.version}`))
    .filter(p => !p.targets.every(t => t.kind.includes('proc-macro')))   // girano solo al compilare
    .map(p => ({ name: p.name, version: p.version, license: p.license || (p.license_file ? 'vedi testo' : '?'), url: p.repository || '', texts: licenseTexts(path.dirname(p.manifest_path)) }));
}

// ── Node ────────────────────────────────────────────────────────────────
function nodePackages(dir) {
  const out = [];
  const walk = nm => {
    let names; try { names = fs.readdirSync(nm); } catch { return; }
    for (const n of names) {
      if (n.startsWith('.')) continue;
      const p = path.join(nm, n);
      if (n.startsWith('@')) { walk(p); continue; }
      let j; try { j = JSON.parse(fs.readFileSync(path.join(p, 'package.json'), 'utf8')); } catch { continue; }
      const lic = typeof j.license === 'string' ? j.license : j.license?.type || (Array.isArray(j.licenses) ? j.licenses.map(l => l.type || l).join(' OR ') : '?');
      const url = typeof j.repository === 'string' ? j.repository : j.repository?.url || j.homepage || '';
      out.push({ name: j.name || n, version: j.version || '', license: lic, url, texts: licenseTexts(p) });
      walk(path.join(p, 'node_modules'));
    }
  };
  walk(path.join(dir, 'node_modules'));
  return out;
}

// ── testo ───────────────────────────────────────────────────────────────
const LINE = '='.repeat(78);
const head = t => `\n${LINE}\n${t}\n${LINE}\n`;
const version = (() => { try { return read(path.join(stage, 'VERSION.txt')); } catch { return ''; } })();

const parts = [];
const PRODUCT = SA ? 'Regia Standalone' : AU ? 'Gaia Audio' : 'Gaia Show';
parts.push(`${PRODUCT.toUpperCase()}${version ? ' ' + version : ''}
© Visual Substance - https://visualsubstance.xyz

Questo file elenca i componenti di terze parti contenuti in ${PRODUCT} o installati
insieme, con le loro licenze. Ogni componente resta dei suoi autori.`);

parts.push(head('COMPONENTI PRINCIPALI') + `
Slint (interfaccia ${SA ? 'della Regia' : AU ? 'della Console Audio' : 'di Show, Console Audio e Regia video'})
  © SixtyFPS GmbH - https://slint.dev
  Usato con la "Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0"
  (testo completo piu' sotto, nel pacchetto "slint"). Il riquadro "Made with Slint" e'
  nella schermata Informazioni (pulsante "i") di ogni app.

${AU ? '' : `GStreamer (motore video) - https://gstreamer.freedesktop.org
  Installato a parte dal suo installatore ufficiale, nella sua cartella (Program Files),
  e caricato come libreria dinamica. Licenza GNU LGPL 2.1 o successiva; i sorgenti sono
  su https://gstreamer.freedesktop.org/src/ . ${PRODUCT} non contiene copie modificate.

NDI® (video in rete)
  NDI® e' un marchio registrato di Vizrt NDI AB - https://ndi.video
  La libreria di runtime NDI non e' inclusa: se serve si installa da ndi.video con la
  sua licenza.

`}${SA ? '' : `Node.js (bridge della Plancia e avviatore dei servizi) - https://nodejs.org
  Licenza MIT e licenze dei suoi componenti: node\\LICENSE in questa cartella.

`}Microsoft Visual C++ Redistributable
  Installato dal Setup con il suo installatore ufficiale, con la licenza Microsoft.

Caratteri (${AU ? 'pagine della Plancia' : 'testo del motore video e della Plancia/Regia'})
  Archivo Black, Barlow, Barlow Condensed, Bebas Neue, Inter, JetBrains Mono,
  Playfair Display, Space Grotesk - da Google Fonts, SIL Open Font License 1.1
  (https://openfontlicense.org). Ogni carattere resta dei suoi autori.`);

// upscaler NVIDIA RTX: nvngx_vsr.dll dall'RTX Video SDK (video-engine/src/rtx.rs), nel Setup solo se
// il motore e' compilato con l'SDK (stage-standalone.ps1, stage.ps1). La licenza dell'SDK chiede di
// ridistribuirlo con condizioni protettive almeno quanto le sue: sono qui sotto
if ([stage, path.join(stage, 'target', 'release')].some(d => fs.existsSync(path.join(d, 'nvngx_vsr.dll')))) parts.push(head('NVIDIA RTX (upscaler del motore video)') + `
NVIDIA RTX Video Super Resolution - © NVIDIA Corporation - https://developer.nvidia.com/rtx-video-sdk
  Il motore video (gaia-video.exe) usa l'NVIDIA RTX Video SDK; nvngx_vsr.dll accanto
  al motore e' un componente di NVIDIA, ridistribuito con la licenza dell'SDK. Funziona solo
  sulle schede NVIDIA RTX; sulle altre il motore usa il suo upscaler.
  NVIDIA, RTX e il logo NVIDIA sono marchi di NVIDIA Corporation. ${PRODUCT} non e'
  sponsorizzato ne' approvato da NVIDIA.
  This software contains source code provided by NVIDIA Corporation.

  Condizioni per nvngx_vsr.dll: e' proprieta' di NVIDIA e dei suoi fornitori; si usa solo
  insieme a ${PRODUCT}. Non e' permesso copiarlo o distribuirlo da solo, modificarlo,
  decompilarlo o disassemblarlo, ne' togliere le note di copyright. E' fornito "COSI' COM'E'",
  senza garanzie di alcun tipo; NVIDIA non risponde di danni derivanti dal suo uso.`);

// voce di Gaia (plancia/gaia-voice.js): solo nel Setup completo
if (fs.existsSync(path.join(stage, 'tools', 'piper', 'piper.exe'))) parts.push(head('PIPER (voce di Gaia nella Plancia)') + `
Piper - https://github.com/rhasspy/piper - licenza MIT. Programma a parte in tools\\piper.
  Usa espeak-ng (https://github.com/espeak-ng/espeak-ng, GNU GPL 3 o successiva), piper-phonemize
  (MIT) e ONNX Runtime (Microsoft, MIT).
  Voce it_IT-paola-medium: https://huggingface.co/rhasspy/piper-voices (condizioni nel suo MODEL_CARD).`);

const groups = new Map();   // testo -> pacchetti
function section(title, list) {
  list.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version, undefined, { numeric: true }));
  parts.push(head(`${title} (${list.length})`) + '\n' + list.map(p => `${p.name} ${p.version} - ${p.license}${p.url ? ' - ' + p.url : ''}`).join('\n'));
  for (const p of list) for (const t of p.texts) {
    const g = groups.get(t.text) || { pkgs: new Set(), text: t.text };
    g.pkgs.add(`${p.name} ${p.version}`); groups.set(t.text, g);
  }
}
const rustAll = rustPackages();
section('LIBRERIE RUST (dentro gli exe)', rustAll);
const npm = SA ? [] : [...nodePackages(path.join(stage, 'plancia')), ...nodePackages(path.join(stage, 'host'))];
const uniq = new Map(npm.map(p => [`${p.name}@${p.version}`, p]));
const npmAll = [...uniq.values()];
if (!SA) section('PACCHETTI NODE (plancia\\node_modules, host\\node_modules)', npmAll);

// ASIO: l'SDK di Steinberg e' compilato in gaia-audio e nel motore video (uscita locale, 11/12/2026)
// (cpal, feature "asio"); il suo testo dalla copia che asio-sys scarica in %TEMP%\asio_sdk (o
// CPAL_ASIO_DIR). Prima di distribuire fuori casa: Steinberg ASIO License firmata (docs/regia-standalone.md)
const asioDir = process.env.CPAL_ASIO_DIR || path.join(require('os').tmpdir(), 'asio_sdk');
let asioText = ''; try { asioText = read(path.join(asioDir, 'LICENSE.txt')); } catch { /* non trovato */ }
parts.push(head(SA ? 'ASIO (uscita audio del motore video)' : AU ? 'ASIO (motore audio)' : 'ASIO (motore audio e motore video)') + `
ASIO is a trademark and software of Steinberg Media Technologies GmbH.
${SA ? "Il motore video (gaia-video.exe) usa" : AU ? "Il motore audio (gaia-audio.exe) usa" : "Il motore audio (gaia-audio.exe) e il motore video (gaia-video.exe) usano"} le interfacce dell'ASIO SDK 2.3 di Steinberg.
${asioText ? '\n' + asioText : 'Licenza: Steinberg ASIO License oppure GPL 3 (www.steinberg.net/asiosdk).'}`);

// Ableton Link (rusty_link, motore video e app Show, 11/12/2026): il testo di Link sta in link/LICENSE.md del
// pacchetto (licenseTexts guarda solo la cartella principale). Prima di distribuire fuori casa:
// licenza proprietaria da Ableton (link-devs@ableton.com) oppure tutto sotto GPL
const link = rustAll.find(p => p.name === 'rusty_link');
if (link) {
  const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--offline', '--locked', '--manifest-path', path.join(repo, 'Cargo.toml')], { maxBuffer: 256 << 20, encoding: 'utf8' }));
  const pk = meta.packages.find(p => p.name === 'rusty_link' && p.version === link.version);
  let txt = ''; try { txt = read(path.join(path.dirname(pk.manifest_path), 'link', 'LICENSE.md')); } catch { /* non trovato */ }
  parts.push(head('Ableton Link (sincronia di tempo e start/stop della timeline)') + `
Ableton Link - © Ableton AG - https://ableton.github.io/link
  ${SA ? 'Il motore video (gaia-video.exe) usa' : "Il motore video (gaia-video.exe) e l'app Show (gaia-show.exe) usano"} Ableton Link (tramite rusty_link)
  per entrare nella sessione Link della rete. Ableton e Link sono marchi di Ableton AG.
${txt ? '\n' + txt : 'Licenza: GNU GPL 2 o successiva, oppure licenza proprietaria di Ableton.'}`);
}

parts.push(head('TESTI DELLE LICENZE'));
for (const g of [...groups.values()].sort((a, b) => b.pkgs.size - a.pkgs.size))
  parts.push(`\n${'-'.repeat(78)}\nUsato da: ${[...g.pkgs].sort().join(', ')}\n${'-'.repeat(78)}\n\n${g.text}\n`);

// pacchetti che dichiarano la licenza senza includerne il testo: i testi standard
const noText = [...rustAll, ...npmAll].filter(p => !p.texts.length);
if (noText.length) {
  const apache = (() => {
    for (const p of rustAll) for (const t of p.texts) if (/Apache License\s+Version 2\.0, January 2004/.test(t.text) && t.text.length > 9000) return t.text;
    return 'Apache License, Version 2.0: https://www.apache.org/licenses/LICENSE-2.0';
  })();
  parts.push(head('TESTI STANDARD per i pacchetti senza file di licenza') + `
Pacchetti: ${noText.map(p => `${p.name} ${p.version} (${p.license})`).join(', ')}

${'-'.repeat(78)}
MIT License

Copyright (c) gli autori del pacchetto (vedi il repository indicato nell'elenco)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software
and associated documentation files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

${'-'.repeat(78)}
Boost Software License - Version 1.0 - August 17th, 2003

Permission is hereby granted, free of charge, to any person or organization obtaining a copy
of the software and accompanying documentation covered by this license (the "Software") to
use, reproduce, display, distribute, execute, and transmit the Software, and to prepare
derivative works of the Software, and to permit third-parties to whom the Software is
furnished to do so, all subject to the following:

The copyright notices in the Software and this entire statement, including the above license
grant, this restriction and the following disclaimer, must be included in all copies of the
Software, in whole or in part, and all derivative works of the Software, unless such copies
or derivative works are solely in the form of machine-executable object code generated by a
source language processor.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, TITLE
AND NON-INFRINGEMENT. IN NO EVENT SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE
SOFTWARE BE LIABLE FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

${'-'.repeat(78)}
${apache}
`);
}

const outFile = path.join(stage, 'LICENZE.txt');
fs.writeFileSync(outFile, parts.join('\n').replace(/\n/g, '\r\n') + '\r\n', 'utf8');
console.log(`LICENZE.txt: ${groups.size} testi, ${Math.round(fs.statSync(outFile).size / 1024)} KB`);
