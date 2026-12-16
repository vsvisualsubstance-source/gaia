'use strict';

const assert = require('node:assert/strict');
const zlib = require('node:zlib');
const { test } = require('node:test');
const G = require('../gdtf-mvr');

// GDTF sintetico: testa mobile 2 modi (16 bit pan/tilt, ruote, shutter, lampada) + barra a 4 pixel
const SPOT = `<?xml version="1.0" encoding="UTF-8"?>
<GDTF DataVersion="1.2">
<FixtureType Name="Test Spot" ShortName="TSpot" Manufacturer="Acme" FixtureTypeID="00000000-0000-0000-0000-000000000001">
 <Wheels>
  <Wheel Name="Color1"><Slot Name="Open" Color="0.3127,0.3290,100"/><Slot Name="Red" Color="0.64,0.33,21.26"/><Slot Name="Blue" Color="0.15,0.06,7.2"/></Wheel>
  <Wheel Name="Gobo1"><Slot Name="Open"/><Slot Name="Dots"/></Wheel>
 </Wheels>
 <Geometries><Geometry Name="Base"><Axis Name="Yoke"><Axis Name="Head"/></Axis></Geometry></Geometries>
 <DMXModes>
  <DMXMode Name="Extended" Geometry="Base">
   <DMXChannels>
    <DMXChannel DMXBreak="1" Offset="1,2" Geometry="Yoke" InitialFunction="Yoke_Pan.Pan.Pan">
     <LogicalChannel Attribute="Pan"><ChannelFunction Name="Pan" Attribute="Pan" DMXFrom="0/2" Default="32768/2" PhysicalFrom="-270" PhysicalTo="270"/></LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="3,4" Geometry="Head">
     <LogicalChannel Attribute="Tilt"><ChannelFunction Name="Tilt" Attribute="Tilt" DMXFrom="0/2" PhysicalFrom="-125" PhysicalTo="125"/></LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="5" Geometry="Head">
     <LogicalChannel Attribute="Shutter1">
      <ChannelFunction Name="Closed" Attribute="Shutter1" DMXFrom="0/1"/>
      <ChannelFunction Name="Shutter" Attribute="Shutter1" DMXFrom="8/1"><ChannelSet Name="Open" DMXFrom="32/1"/></ChannelFunction>
      <ChannelFunction Name="Strobe" Attribute="Shutter1Strobe" DMXFrom="64/1"/>
     </LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="6" Geometry="Head">
     <LogicalChannel Attribute="Dimmer"><ChannelFunction Name="Dimmer" Attribute="Dimmer" DMXFrom="0/1"/></LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="7" Geometry="Head">
     <LogicalChannel Attribute="Color1"><ChannelFunction Name="Color" Attribute="Color1" Wheel="Color1" DMXFrom="0/1">
      <ChannelSet Name="Open" DMXFrom="0/1" WheelSlotIndex="1"/><ChannelSet Name="Red" DMXFrom="10/1" WheelSlotIndex="2"/><ChannelSet Name="Blue" DMXFrom="20/1" WheelSlotIndex="3"/>
     </ChannelFunction></LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="8" Geometry="Head">
     <LogicalChannel Attribute="Gobo1"><ChannelFunction Name="Gobo" Attribute="Gobo1" Wheel="Gobo1" DMXFrom="0/1">
      <ChannelSet Name="Open" DMXFrom="0/1" WheelSlotIndex="1"/><ChannelSet Name="Dots" DMXFrom="12/1" WheelSlotIndex="2"/>
     </ChannelFunction></LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="10" Geometry="Base">
     <LogicalChannel Attribute="Control1"><ChannelFunction Name="Ctrl" Attribute="Control1" DMXFrom="0/1" Default="0/1">
      <ChannelSet Name="Lamp On" DMXFrom="200/1"/><ChannelSet Name="Lamp Off" DMXFrom="220/1"/>
     </ChannelFunction></LogicalChannel>
    </DMXChannel>
    <DMXChannel DMXBreak="1" Offset="" Geometry="Head"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
    <DMXChannel DMXBreak="2" Offset="1" Geometry="Head"><LogicalChannel Attribute="Zoom"/></DMXChannel>
   </DMXChannels>
  </DMXMode>
  <DMXMode Name="Basic" Geometry="Base">
   <DMXChannels>
    <DMXChannel DMXBreak="1" Offset="1" Geometry="Yoke"><LogicalChannel Attribute="Pan"><ChannelFunction Attribute="Pan" PhysicalFrom="-270" PhysicalTo="270"/></LogicalChannel></DMXChannel>
    <DMXChannel DMXBreak="1" Offset="2" Geometry="Head"><LogicalChannel Attribute="Tilt"/></DMXChannel>
    <DMXChannel DMXBreak="1" Offset="3" Geometry="Head"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
   </DMXChannels>
  </DMXMode>
 </DMXModes>
</FixtureType>
</GDTF>`;

const BAR = `<GDTF DataVersion="1.1"><FixtureType Name="Pix Bar" Manufacturer="Acme">
 <Geometries>
  <Geometry Name="Body">
   <GeometryReference Name="P1" Geometry="Pixel"><Break DMXBreak="1" DMXOffset="2"/></GeometryReference>
   <GeometryReference Name="P2" Geometry="Pixel"><Break DMXBreak="1" DMXOffset="5"/></GeometryReference>
  </Geometry>
  <Geometry Name="Pixel"/>
 </Geometries>
 <DMXModes><DMXMode Name="8ch">
  <DMXChannels>
   <DMXChannel DMXBreak="1" Offset="1" Geometry="Body"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
   <DMXChannel DMXBreak="1" Offset="1" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_R"/></DMXChannel>
   <DMXChannel DMXBreak="1" Offset="2" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_G"/></DMXChannel>
   <DMXChannel DMXBreak="1" Offset="3" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_B"/></DMXChannel>
  </DMXChannels>
 </DMXMode></DMXModes>
</FixtureType></GDTF>`;

test('zip: roundtrip store + deflate, name lookup ignores case and folders', () => {
  const buf = G.zip([{ name: 'description.xml', data: 'ciao <x/>' }, { name: 'models/3ds/a.3ds', data: Buffer.from([1, 2, 3]) }]);
  const z = G.unzip(buf);
  assert.deepEqual(z.names, ['description.xml', 'models/3ds/a.3ds']);
  assert.equal(z.get('Description.XML').toString(), 'ciao <x/>');
  assert.deepEqual([...z.get('a.3ds')], [1, 2, 3]);
  assert.equal(z.get('nope'), null);
  assert.equal(G.crc32(Buffer.from('123456789')), 0xcbf43926);
  assert.throws(() => G.unzip(Buffer.from('not a zip at all, definitely not')), /zip/);
  // deflate vero: .xml e' compresso
  const big = 'abc'.repeat(1000), b2 = G.zip([{ name: 'x.xml', data: big }]);
  assert.ok(b2.length < 1000);
  assert.equal(G.unzip(b2).get('x.xml').toString(), big);
  assert.equal(zlib.inflateRawSync(zlib.deflateRawSync(Buffer.from('k'))).toString(), 'k');
});

test('dmx8 and xyY colours', () => {
  assert.equal(G.dmx8('32768/2'), 128);
  assert.equal(G.dmx8('200/1'), 200);
  assert.equal(G.dmx8('12'), 12);
  assert.equal(G.dmx8('16777215/3'), 255);
  assert.equal(G.dmx8('x'), null);
  const red = G.xyYToRgb('0.64,0.33,21.26');
  assert.ok(red[0] === 1 && red[1] < 0.05 && red[2] < 0.05, String(red));
  const white = G.xyYToRgb('0.3127,0.3290,100');
  assert.ok(white.every(c => c > 0.95), String(white));
  assert.equal(G.xyYToRgb(''), null);
});

test('GDTF: one model per DMX mode, fine channels, gaps, wheels, shutter open, lamp, ranges', () => {
  const [ext, basic] = G.gdtfToModels(SPOT);
  assert.equal(ext.model, 'Acme Test Spot 10ch');
  assert.equal(ext.manufacturer, 'Acme');
  assert.equal(ext.kind, 'heads');
  assert.equal(ext.source, 'gdtf');
  assert.equal(ext.gdtfMode, 'Extended');
  assert.deepEqual(ext.channels, ['pan', 'pan_fine', 'tilt', 'tilt_fine', 'shutter', 'dimmer', 'color', 'gobo', 'ch_9', 'control']);
  assert.equal(ext.pan_range, 540);
  assert.equal(ext.tilt_range, 250);
  assert.deepEqual(ext.colors.map(c => [c.name, c.value]), [['White', 0], ['Red', 10], ['Blue', 20]]);
  assert.deepEqual(ext.colors[0].rgb, [1, 1, 1]);
  assert.equal(ext.colors[1].rgb[0], 1);
  assert.deepEqual(ext.gobos, [{ name: 'Open', value: 0 }, { name: 'Dots', value: 12 }]);
  assert.match(ext.defaults, /shutter=32/);
  assert.match(ext.defaults, /control=0/);
  assert.match(ext.notes, /1 canali su altri break/);
  assert.equal(basic.model, 'Acme Test Spot 3ch');
  assert.deepEqual(basic.channels, ['pan', 'tilt', 'dimmer']);
  assert.equal(basic.pan_range, 540);
});

test('GDTF: lamp channel via LampControl, pixel bar expanded from GeometryReference breaks', () => {
  const lamp = SPOT.replace(/Control1/g, 'LampControl');
  const [m] = G.gdtfToModels(lamp);
  assert.deepEqual(m.lamp, { channel: 'lamp', on: 200, off: 220, hold: 5 });
  const [bar] = G.gdtfToModels(BAR);
  assert.equal(bar.kind, 'chase');
  assert.deepEqual(bar.channels, ['dimmer', 'red', 'green', 'blue', 'red_2', 'green_2', 'blue_2']);
  assert.throws(() => G.gdtfToModels('<GDTF/>'), /FixtureType/);
});

test('readGdtf from a .gdtf zip', () => {
  const r = G.readGdtf(G.zip([{ name: 'description.xml', data: SPOT }]), { gdtf: 'Acme@Test_Spot.gdtf' });
  assert.equal(r.vendor, 'Acme');
  assert.equal(r.name, 'Acme Test Spot');
  assert.equal(r.models.length, 2);
  assert.equal(r.models[0].gdtf, 'Acme@Test_Spot.gdtf');
  assert.throws(() => G.readGdtf(G.zip([{ name: 'x.txt', data: 'x' }])), /description\.xml/);
});

test('MVR helpers: matrix and addresses', () => {
  assert.deepEqual(G.parseMatrix('{1,0,0}{0,1,0}{0,0,1}{1000,-2000,6500}').o, [1000, -2000, 6500]);
  assert.equal(G.parseMatrix('{1,0,0}'), null);
  assert.deepEqual(G.mvrAddress('513'), { universe: 2, address: 1 });
  assert.deepEqual(G.mvrAddress('1'), { universe: 1, address: 1 });
  assert.deepEqual(G.mvrAddress('3.101'), { universe: 3, address: 101 });
  assert.equal(G.mvrAddress('0'), null);
  assert.equal(G.mvrAddress(''), null);
});

const SCENE = `<?xml version="1.0" encoding="UTF-8"?>
<GeneralSceneDescription verMajor="1" verMinor="6">
 <Scene><Layers>
  <Layer name="Luci" uuid="L1">
   <Matrix>{1,0,0}{0,1,0}{0,0,1}{0,0,500}</Matrix>
   <ChildList>
    <Fixture name="Spot 1" uuid="F1">
     <Matrix>{1,0,0}{0,1,0}{0,0,1}{-2000,3000,6000}</Matrix>
     <GDTFSpec>Acme@Test_Spot.gdtf</GDTFSpec><GDTFMode>Basic</GDTFMode>
     <Addresses><Address break="0">513</Address></Addresses><FixtureID>101</FixtureID>
    </Fixture>
    <GroupObject name="Truss A" uuid="G1">
     <Matrix>{0,1,0}{-1,0,0}{0,0,1}{1000,0,0}</Matrix>
     <ChildList>
      <Fixture name="Spot 2" uuid="F2">
       <Matrix>{1,0,0}{0,1,0}{0,0,1}{2000,0,0}</Matrix>
       <GDTFSpec>Acme@Test_Spot</GDTFSpec><GDTFMode>Extended</GDTFMode>
       <Addresses><Address break="0">1.20</Address></Addresses>
      </Fixture>
      <Fixture name="Wash" uuid="F3"><GDTFSpec>Other@Wash.gdtf</GDTFSpec><GDTFMode>M</GDTFMode><Addresses><Address break="0">40</Address></Addresses></Fixture>
     </ChildList>
    </GroupObject>
    <Truss name="T" uuid="T1"><Matrix>{1,0,0}{0,1,0}{0,0,1}{0,0,0}</Matrix></Truss>
   </ChildList>
  </Layer>
 </Layers></Scene>
</GeneralSceneDescription>`;

test('MVR import: hierarchy, positions in metres, patch, embedded and library GDTF, missing ones', () => {
  const gdtf = G.zip([{ name: 'description.xml', data: SPOT }]);
  const wash = G.zip([{ name: 'description.xml', data: BAR.replace('Pix Bar', 'Wash') }]);
  const mvr = G.zip([{ name: 'GeneralSceneDescription.xml', data: SCENE }, { name: 'Acme@Test_Spot.gdtf', data: gdtf }]);
  let r = G.readMvr(mvr);
  assert.equal(r.fixtures.length, 3);
  const [a, b, c] = r.fixtures;
  assert.deepEqual([a.name, a.x, a.y, a.z, a.universe, a.address, a.fixtureId, a.layer], ['Spot 1', -2, 3, 6.5, 2, 1, '101', 'Luci']);
  assert.equal(a.model, 'Acme Test Spot 3ch');
  // gruppo ruotato di 90 gradi: +2 m in x locale -> +2 m in y
  assert.deepEqual([b.x, b.y, b.z, b.rot, b.universe, b.address], [1, 2, 0.5, 90, 1, 20]);
  assert.equal(b.model, 'Acme Test Spot 10ch');
  assert.equal(b.gdtf, 'Acme@Test_Spot.gdtf');
  assert.deepEqual(Object.keys(r.gdtf), ['Acme@Test_Spot.gdtf', 'Other@Wash.gdtf']);
  assert.equal(r.gdtf['Acme@Test_Spot.gdtf'].from, 'mvr');
  assert.equal(r.gdtf['Other@Wash.gdtf'].missing, true);
  assert.equal(c.model, undefined);
  assert.equal(r.other.truss, 1);
  assert.ok(r.files['Acme@Test_Spot.gdtf']);
  // dalla libreria locale
  r = G.readMvr(mvr, { lookup: f => f === 'Other@Wash.gdtf' ? wash : null });
  assert.equal(r.gdtf['Other@Wash.gdtf'].from, 'libreria');
  assert.equal(r.fixtures[2].model, 'Acme Wash 7ch');
  assert.throws(() => G.readMvr(G.zip([{ name: 'a.xml', data: '<x/>' }])), /GeneralSceneDescription/);
});

test('MVR export -> import roundtrip', () => {
  const gdtf = G.zip([{ name: 'description.xml', data: SPOT }]);
  const buf = G.writeMvr({ name: 'Prova', version: '1', files: { 'Acme@Test_Spot.gdtf': gdtf }, fixtures: [
    { id: 'p-1', name: 'MH1 <a&b>', x: -3, y: 2.5, z: 7, rot: 90, universe: 2, address: 1, gdtf: 'Acme@Test_Spot.gdtf', gdtfMode: 'Extended' },
    { id: 'p-2', name: 'PAR', x: 1, y: 0, z: 0.2, universe: 1, address: 100, model: 'Generic/Par 7ch' },
    { id: 'p-3', name: 'Nopatch', x: 0, y: 0, z: 0, universe: 0, address: 0, model: 'X' },
  ] });
  const r = G.readMvr(buf);
  assert.equal(r.fixtures.length, 3);
  const [a, b, c] = r.fixtures;
  assert.deepEqual([a.name, a.x, a.y, a.z, a.rot, a.universe, a.address, a.model], ['MH1 <a&b>', -3, 2.5, 7, 90, 2, 1, 'Acme Test Spot 10ch']);
  assert.deepEqual([b.gdtf, b.universe, b.address], ['Generic_Par 7ch.gdtf', 1, 100]);
  assert.equal(c.universe, 0);
  assert.match(a.uuid, /^[0-9A-F]{8}-[0-9A-F]{4}-5/);
  // uuid stabili tra due esportazioni
  assert.equal(G.readMvr(G.writeMvr({ fixtures: [{ id: 'p-1', name: 'x' }] })).fixtures[0].uuid, a.uuid);
  // scena vuota valida
  assert.equal(G.readMvr(G.writeMvr({})).fixtures.length, 0);
});

test('HTTP route: GDTF saved to library, MVR resolved from it, export embeds it', async () => {
  const fs = require('node:fs'), os = require('node:os'), path = require('node:path'), http = require('node:http');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gdtf-lib-'));
  const handle = G.route({ dir, max: 1024 * 1024 });
  const srv = http.createServer(handle);
  await new Promise(r => srv.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${srv.address().port}`;
  try {
    const gdtf = G.zip([{ name: 'description.xml', data: SPOT }]);
    let r = await fetch(`${base}/api/gdtf?name=${encodeURIComponent('..\\..\\Acme@Test_Spot.gdtf')}`, { method: 'POST', body: gdtf }).then(x => x.json());
    assert.equal(r.ok, true);
    assert.equal(r.models.length, 2);
    assert.deepEqual(fs.readdirSync(dir), ['Acme@Test_Spot.gdtf']);
    // MVR che cita il gdtf senza includerlo
    const mvr = G.zip([{ name: 'GeneralSceneDescription.xml', data: SCENE }]);
    r = await fetch(`${base}/api/mvr`, { method: 'POST', body: mvr }).then(x => x.json());
    assert.equal(r.ok, true);
    assert.equal(r.files, undefined);
    assert.equal(r.gdtf['Acme@Test_Spot.gdtf'].from, 'libreria');
    assert.equal(r.fixtures[0].model, 'Acme Test Spot 3ch');
    // export: il gdtf della libreria torna dentro
    const res = await fetch(`${base}/api/mvr/export`, { method: 'POST', body: JSON.stringify({ name: 'Show prova', fixtures: [{ id: 'a', name: 'MH1', x: 1, y: 2, z: 3, universe: 1, address: 1, gdtf: 'Acme@Test_Spot.gdtf', gdtfMode: 'Basic' }] }) });
    assert.equal(res.headers.get('x-gdtf-embedded'), '1');
    assert.match(res.headers.get('content-disposition'), /Show_prova\.mvr/);
    const back = G.readMvr(Buffer.from(await res.arrayBuffer()));
    assert.equal(back.gdtf['Acme@Test_Spot.gdtf'].from, 'mvr');
    assert.equal(back.fixtures[0].model, 'Acme Test Spot 3ch');
    // errori leggibili, file troppo grande
    r = await fetch(`${base}/api/gdtf?name=x.gdtf`, { method: 'POST', body: 'nope' }).then(x => x.json());
    assert.equal(r.ok, false);
    const big = await fetch(`${base}/api/mvr`, { method: 'POST', body: Buffer.alloc(2 * 1024 * 1024) }).catch(e => e);
    assert.ok(big instanceof Error || big.status === 413);
  } finally { srv.close(); fs.rmSync(dir, { recursive: true, force: true }); }
});
