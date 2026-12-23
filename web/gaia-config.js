// Dove sono Node-RED, il broker MQTT (WebSocket) e i servizi del Core, per le pagine di web/.
// Una sola cartella per tutti i posti che le servono (23/12/2026, prima c'era una copia per OPS
// in ops/gaia-portable/web con porte e IP cambiati a mano). Il posto si riconosce dalla porta
// della pagina, oppure da ?site=core|ops|pi:
//   core  Node-RED del Core :1880, broker ws :9001
//   ops   Node-RED "portable" di OPS :1881, broker ws :19001
//   pi    pagine DMX servite dal Pi stesso (:8099, pi/dmx), broker locale ws :9001
// Il broker si cerca prima sull'host da cui arriva la pagina, poi LAN, poi Tailscale.
(function () {
  const SITES = {
    core: { nrPort: 1880, mqttWs: 9001, lan: '192.168.1.142', ts: '100.94.220.65' },
    ops:  { nrPort: 1881, mqttWs: 19001, lan: '192.168.1.240', ts: '100.91.251.83' },
    pi:   { nrPort: 1880, mqttWs: 9001, lan: '', ts: '' },
  };
  const q = new URLSearchParams(location.search).get('site');
  const site = SITES[q] ? q : location.port === '1881' ? 'ops' : location.port === '8099' ? 'pi' : 'core';
  const s = SITES[site];
  const here = /^https?:$/.test(location.protocol) && location.hostname ? location.hostname : '';
  const brokers = [...new Set([here, s.lan, s.ts].filter(Boolean))];
  if (!brokers.length) brokers.push(SITES.core.lan);
  window.GAIA = {
    site, ...s,
    brokers,
    // Node-RED di questo posto (API /gaia/..., WebSocket /gaia)
    nr: `http://${here || s.lan || SITES.core.lan}:${s.nrPort}`,
    nrWs: path => `${location.protocol === 'https:' ? 'wss:' : 'ws:'}//${here || s.lan || SITES.core.lan}:${s.nrPort}${path}`,
    // servizi che stanno solo sul Core (backend admin :8765, MJPEG :8766)
    core: { lan: SITES.core.lan, ts: SITES.core.ts },
  };
})();
