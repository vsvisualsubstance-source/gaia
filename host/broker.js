'use strict';
// Broker MQTT di una macchina Gaia Show (5/12/2026): al posto del Mosquitto in Docker di touring e OPS,
// dentro l'avviatore (host.js). TCP 11883 per bridge e motori, WebSocket 19001 per le pagine della
// Plancia (sottoprotocollo "mqtt"). Messaggi trattenuti in memoria: dopo un riavvio li ripubblica chi
// li possiede (agent, motori, bridge), come succede gia' riavviando Mosquitto senza persistenza.
//
// Se la porta e' gia' occupata (un Mosquitto c'e' gia', o un altro avviatore) non parte: si usa
// quello che c'e'.
const net = require('net');
const http = require('http');
const { WebSocketServer, createWebSocketStream } = require('ws');
const { Aedes } = require('aedes');

const listen = (srv, port, host) => new Promise((resolve, reject) => {
  const onErr = e => { srv.off('listening', onOk); reject(e); };
  const onOk = () => { srv.off('error', onErr); resolve(); };
  srv.once('error', onErr).once('listening', onOk);
  srv.listen(port, host);
});

// porta occupata da qualcuno che risponde? (un broker gia' acceso)
const busy = (port, host = '127.0.0.1') => new Promise(resolve => {
  const s = net.connect({ port, host });
  s.setTimeout(1000);
  s.once('connect', () => { s.destroy(); resolve(true); });
  s.once('error', () => resolve(false));
  s.once('timeout', () => { s.destroy(); resolve(false); });
});

async function startBroker({ tcp = 11883, ws = 19001, host = '0.0.0.0', log = console.log } = {}) {
  if (await busy(tcp)) {
    log(`broker: porta ${tcp} gia' in uso, uso il broker che c'e'`);
    return { own: false, tcp, ws, close: async () => {} };
  }
  const broker = await Aedes.createBroker({ id: 'gaia-host' });
  const tcpSrv = net.createServer(broker.handle);
  await listen(tcpSrv, tcp, host);
  const tcpPort = tcpSrv.address().port;
  let httpSrv = null, wsPort = null;
  if (ws !== false && ws != null) {
    httpSrv = http.createServer((req, res) => { res.writeHead(426); res.end('MQTT su WebSocket'); });
    const wss = new WebSocketServer({ server: httpSrv, handleProtocols: p => (p.has('mqtt') ? 'mqtt' : p.has('mqttv3.1') ? 'mqttv3.1' : false) });
    wss.on('connection', (sock, req) => broker.handle(createWebSocketStream(sock), req));
    try {
      await listen(httpSrv, ws, host);
      wsPort = httpSrv.address().port;
    } catch (e) {
      log(`broker: WebSocket ${ws} non disponibile (${e.code || e.message}): le pagine della Plancia non avranno MQTT`);
      httpSrv = null;
    }
  }
  let clients = 0;
  broker.on('client', () => { clients++; });
  broker.on('clientDisconnect', () => { clients = Math.max(0, clients - 1); });
  log(`broker: MQTT ${tcpPort}${wsPort ? `, WebSocket ${wsPort}` : ''}`);
  return {
    own: true, tcp: tcpPort, ws: wsPort,
    clients: () => clients,
    close: () => new Promise(resolve => {
      httpSrv?.close();
      tcpSrv.close();
      broker.close(() => resolve());
    }),
  };
}

module.exports = { startBroker, busy };
