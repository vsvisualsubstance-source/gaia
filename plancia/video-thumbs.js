'use strict';
// Miniature dei video per la timeline della Plancia (3/12/2026): un fotogramma a circa 1 s, 320x180
// con le bande se serve, estratto con GStreamer (gst-launch-1.0, lo stesso del motore video).
// Una volta sola per file: data/video-thumbs/<hash di percorso, misura e data>.jpg.
//   thumb(abs) -> Promise<percorso del jpg> (o errore se GStreamer manca o il file non si decodifica)

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { spawn } = require('child_process');

const DIR = process.env.VIDEO_THUMBS_DIR || path.join(__dirname, 'data', 'video-thumbs');
const MAX_PAR = 2;          // gst-launch insieme al massimo
const TIMEOUT_MS = 8000;

function gstLaunch() {
  const roots = [process.env.GSTREAMER_1_0_ROOT_MSVC_X86_64, path.join(process.env.LOCALAPPDATA || '', 'Programs', 'gstreamer', '1.0', 'msvc_x86_64'),
    'C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64', 'C:\\gstreamer\\1.0\\msvc_x86_64'].filter(Boolean);
  for (const r of roots) {
    const exe = path.join(r, 'bin', 'gst-launch-1.0.exe');
    if (fs.existsSync(exe)) return exe;
  }
  return 'gst-launch-1.0';
}
const GST = gstLaunch();

let running = 0;
const queue = [];
const pending = new Map();   // chiave -> Promise (stesso file chiesto due volte: una estrazione)

function next() {
  while (running < MAX_PAR && queue.length) {
    const job = queue.shift();
    running++;
    job().finally(() => { running--; next(); });
  }
}

// estrazione: fotogrammi a 2 al secondo in una cartella temporanea; il terzo (1 s) o l'ultimo che c'e'
function extract(abs, out) {
  return new Promise((resolve, reject) => {
    const tmp = fs.mkdtempSync(path.join(DIR, 'tmp-'));
    const pat = path.join(tmp, 'f%03d.jpg').replace(/\\/g, '/');
    // barre normali: gst-launch legge la barra rovesciata come carattere speciale (C:\gaia\... non si apriva)
    const args = ['-q', 'filesrc', `location=${abs.replace(/\\/g, '/')}`, '!', 'decodebin', '!', 'videoconvert', '!', 'videorate', '!', 'video/x-raw,framerate=2/1', '!',
      'videoscale', 'add-borders=true', '!', 'video/x-raw,width=320,height=180,pixel-aspect-ratio=1/1', '!', 'jpegenc', 'quality=72', '!',
      'multifilesink', `location=${pat}`, 'max-files=4'];
    let done = false;
    const p = spawn(GST, args, { windowsHide: true, stdio: 'ignore' });
    const finish = err => {
      if (done) return;
      done = true;
      clearInterval(poll); clearTimeout(tm);
      try { p.kill(); } catch { /* gia' finito */ }
      setTimeout(() => {
        let files = [];
        try { files = fs.readdirSync(tmp).filter(f => f.endsWith('.jpg')).sort(); } catch { /* niente */ }
        const pick = files.includes('f002.jpg') ? 'f002.jpg' : files[files.length - 1];
        try {
          if (!pick) throw err || new Error('nessun fotogramma');
          fs.copyFileSync(path.join(tmp, pick), out);
          resolve(out);
        } catch (e) { reject(e); } finally { fs.rm(tmp, { recursive: true, force: true }, () => {}); }
      }, 150);
    };
    // basta il fotogramma a 1 s: fermo il processo (altrimenti decodifica tutto il file)
    const poll = setInterval(() => { try { if (fs.existsSync(path.join(tmp, 'f003.jpg'))) finish(); } catch { /* */ } }, 100);
    const tm = setTimeout(() => finish(new Error('tempo scaduto')), TIMEOUT_MS);
    p.on('error', e => finish(e));
    p.on('exit', () => finish(new Error('GStreamer non ha decodificato il file')));
  });
}

async function thumb(abs) {
  const st = await fs.promises.stat(abs);
  const key = crypto.createHash('sha1').update(`${abs.toLowerCase()}|${st.size}|${Math.round(st.mtimeMs)}`).digest('hex').slice(0, 20);
  const out = path.join(DIR, key + '.jpg');
  if (fs.existsSync(out)) return out;
  if (pending.has(key)) return pending.get(key);
  await fs.promises.mkdir(DIR, { recursive: true });
  const pr = new Promise((resolve, reject) => { queue.push(() => extract(abs, out).then(resolve, reject)); next(); });
  pending.set(key, pr);
  pr.finally(() => pending.delete(key)).catch(() => {});
  return pr;
}

module.exports = { thumb, DIR, GST };
