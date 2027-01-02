'use strict';
// Processo figlio di midi-in.js (02/01/2027): apre le porte MIDI in ingresso e manda i messaggi alla Plancia.
// Sta a parte perche' la libreria MIDI di Windows, quando un controller si stacca, puo' chiudere il processo
// intero, e perche' una porta aperta puo' restare sorda (avvio del PC, riattacco): cosi' si rifa' solo questo.
//   argv[2] = {porte: [nomi da aprire], pollMs, provaMs}
//   -> {t:'elenco', list} a ogni giro · {t:'aperta', name} · {t:'errore', name, e} · {t:'m', name, type, msg}
//   -> {t:'muto', name} / {t:'vivo', name}: risposta alla domanda "chi sei?" (solo LPD8, che risponde sempre)
const o = JSON.parse(process.argv[2] || '{}');
const easymidi = require('easymidi');
const manda = x => { if (process.connected) process.send(x, () => {}); };
const CHI_SEI = [0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7], RISPONDE = /lpd8/i;
const elenco = () => { try { return easymidi.getInputs(); } catch { return []; } };

manda({ t: 'elenco', list: elenco() });
for (const name of o.porte || []) {
  try {
    const input = new easymidi.Input(name);
    const s = { at: 0, mute: 0 };
    for (const type of ['cc', 'noteon', 'noteoff']) input.on(type, msg => { s.at = Date.now(); manda({ t: 'm', name, type, msg }); });
    manda({ t: 'aperta', name });
    if (!RISPONDE.test(name) || !o.provaMs) continue;
    input.on('sysex', () => { s.at = Date.now(); });
    let out = null; try { out = new easymidi.Output(name); } catch { continue; }
    const prova = () => {
      const da = Date.now();
      try { out.send('sysex', CHI_SEI); } catch { return; }
      setTimeout(() => {
        const ok = s.at >= da; s.mute = ok ? 0 : s.mute + 1;
        if (ok) manda({ t: 'vivo', name }); else if (s.mute === 3) manda({ t: 'muto', name });
        setTimeout(prova, ok ? o.provaMs : 500);
      }, 1000);
    };
    setTimeout(prova, 500);
  } catch (e) { manda({ t: 'errore', name, e: e.message }); }
}
setInterval(() => manda({ t: 'elenco', list: elenco() }), o.pollMs || 3000);
process.on('disconnect', () => process.exit(0));
