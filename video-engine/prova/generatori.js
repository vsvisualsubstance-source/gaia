// Prova di tutti i generatori sul motore vero, uno dopo l'altro sul canale 1 (27/12/2026).
// Trova quello che i test non vedono: un generatore che chiude il motore o che non parte.
//   node video-engine/prova/generatori.js PORTA [nomi,separati,da,virgole]
// Solo con un motore di PROVA (--port 8799 --state a parte), mai 8791: cambia quello che e' in onda.
const fs = require('fs'), path = require('path');
const port = +process.argv[2];
if (!port || port === 8791) { console.log('serve la porta di un motore di prova (non 8791)'); process.exit(2); }
const rs = fs.readFileSync(path.join(__dirname, '../../gaia-link/src/regia.rs'), 'utf8');
const tutti = [...rs.match(/pub const GENS[^=]*= \[([^\]]*)\]/)[1].matchAll(/"([^"]+)"/g)].map(m => m[1]);
const nomi = process.argv[3] ? process.argv[3].split(',') : tutti;
const NERI = ['black', 'solid', 'strobe', 'text', 'spectra']; // possono essere vuoti senza audio o testo
const ws = new WebSocket(`ws://127.0.0.1:${port}`);
ws.binaryType = 'arraybuffer';
let ch = null, peso = 0, ora = '(collegamento)', finito = false;
const attesa = ms => new Promise(r => setTimeout(r, ms)), manda = o => ws.send(JSON.stringify(o));
const canali = o => {
  if (Array.isArray(o)) return o[0] && typeof o[0] === 'object' && 'src' in o[0] && 'fader' in o[0] ? o : null;
  if (o && typeof o === 'object') for (const k in o) { const r = canali(o[k]); if (r) return r; }
  return null;
};
ws.onmessage = e => {
  if (typeof e.data !== 'string') {
    const b = new Uint8Array(e.data);
    if (Buffer.from(b.slice(1, 1 + b[0])).toString() === 'c0') peso = b.length;
    return;
  }
  try { ch = canali(JSON.parse(e.data)) || ch; } catch { /* non e' uno stato */ }
};
const caduto = () => { if (!finito) { console.log(`IL MOTORE SI E' CHIUSO con ${ora}: il motivo e' nel suo log (CADUTO)`); process.exit(1); } };
ws.onerror = caduto;
ws.onclose = caduto;
ws.onopen = async () => {
  await attesa(6000); // gli shader piu' lunghi
  const male = [];
  for (const g of nomi) {
    ora = g;
    manda({ cmd: 'preview', from: 'prova', want: { c0: 10 } });
    manda({ cmd: 'ch.set', ch: 0, src: g, bus: 'A', fader: 1 });
    await attesa(300);
    peso = 0;
    await attesa(1200);
    const ok = ch?.[0]?.src === g && peso > (NERI.includes(g) ? 0 : 1300);
    if (!ok) male.push(g);
    console.log(ok ? 'ok   ' : 'MALE ', g.padEnd(10), `anteprima ${peso} byte`);
  }
  finito = true;
  console.log(male.length ? `non vanno: ${male.join(', ')}` : `tutti e ${nomi.length} a posto`);
  process.exit(male.length ? 1 : 0);
};
