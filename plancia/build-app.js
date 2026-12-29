#!/usr/bin/env node
'use strict';

const fs = require('fs');
const path = require('path');

const appModules = [
  '00-core-state.js',
  '05-widget-registry.js',
  '06-message-bus.js',
  '10-show-data.js',
  '20-layout-and-templates.js',
  '30-show-engine.js',
  '31-clock-health.js',
  '32-clock-panel.js',
  '40-widget-rendering.js',
  '41-widget-interactions.js',
  '42-control-widgets.js',
  '43-timeline-widget.js',
  '43-timeline-tracks.js',
  '44-scene-widgets.js',
  '49-dmx-output.js',
  '50-bridge-sync.js',
  '51-midi.js',
  '51b-control.js',
  '51c-mano.js',
  '52-audio-console.js',
  '53-audio-timeline.js',
  '54-engine-video-timeline.js',
  '55-regia-lanes.js',
  '60-stage-rendering.js',
  '61-stage-fixtures.js',
  '62-dmx-groups.js',
  '63-dmx-scenes.js',
  '63-scene-matrix.js',
  '63-palette-catalog.js',
  '63-head-motion.js',
  '63-head-motion-ui.js',
  '63-chase.js',
  '63-chase-ui.js',
  '63-light-fx.js',
  '63-light-fx-ui.js',
  '64-dmx-models.js',
  '64-head-controls.js',
  '65-stage-ai.js',
  '64-timeline-music.js',
  '65-timeline-ai.js',
  '65-timeline-prepare.js',
  '66-video-timeline.js',
  '67-magicq-import.js',
  '68-fixture-library.js',
  '68b-gdtf-mvr.js',
  '69-project-models.js',
  '70-gaia-mqtt.js',
  '71-gaia-widgets.js',
  '72-gaia-interactions.js',
  '72b-gaia-timeline.js',
  '72c-gaia-volto.js',
  '73-gaia-simulation.js',
  '74-show-assistant.js',
  '80-animation-loop.js',
  '90-settings-and-bootstrap.js',
  '92-projects.js',
  '93-fixture-colors.js',
  '94-console-widgets.js',
  '95-help-tour.js',
  '95-project-wizard.js',
  '96-audio-rigs.js',
  '96-rig-config.js',
  '96-channel-test.js',
  '97-stage-space.js',
  '98-device-panel.js',
  '62-light-frames.js',
  '63-render3d.js',
  '63-mapping.js',
  '97-devices.js',
  '98-dmx-export.js',
  '99-laser.js',
  '99-laser-scenes.js',
  '99-laser-import.js',
  '99-demo-project.js',
  '999-start.js'
];

// Solo per la build di test (test/browser-harness.js): espone al browser headless
// le parti interne che i test di caratterizzazione fotografano. La build normale
// (app.js servito ai tablet) non le contiene.
const TEST_HOOKS = `
window.__planciaTest={
  get L(){return L},set L(v){L=v},
  G,W,P,TPL,DEF,NAMES,argsOf,out,set,setXY,send,fire,flush,render,ensureStageData,widgetType,WIDGET_TYPES,
  receive,gIn,SH,DMX_OUTPUT,lfStart,lfAudio,lfBegin,lfEnd,lfStop,lfUpload,syncWallVideoPlayers,wallVideoPlayers,mqttTopics,showClock,drawRender,ensureHeadPool,
  store,projLoad,projUpdate,projDelete,wzCreate,wzGroupPlan,optimizeItems,syncGroupFadersFromTD,openProjectOptimize,tlTrackVisible,tlTrackDefs,openSceneEditor,openSceneMatrix,cueSceneFields,openSheet,openFixEditor,AU,auLoad,auCmd,auBpm,auPhase,auPhaseMs,timelineToTD,timelineFromTD,demoProjectLayout,timelineAuditData,auditTimeline,openTimelineAudit,openTimelineAI,save,pdDevice,audioDoc,openAudioCueEditor,toggleAudioActive,openSpaceEditor,uploadPlanImage,recAudioOpen,recAudioSync,recAudioClose,renderRecord,lzsAnimate,laserAxes,laserPoint,openPaletteCatalog,openPaletteEditor,openDevices,renderDevices,devicesFromBridge,auPlaylistFromFolder,auFolderTracks,auMidiBrowse,tlWithGaps,tlEnd,LZ_SENT,laserSimScene,get LZ_REC(){return LZ_REC},set LZ_REC(v){LZ_REC=v},fixtureTdValue,FIX_TYPES,auPhraseGrid,set palSend(f){PAL_SEND=f},drawRealLaser,laserRenderLight,get renderRec(){return renderRec},get planEdit(){return planEdit},get stageUI(){return _stageUI},
  stageProj(){const w=page().widgets.find(x=>x.type==='stage'),c=document.querySelector('.w[data-id="'+w.id+'"] canvas'),r=c.getBoundingClientRect();return{proj:_stageUI[w.id].proj,r:{left:r.left,top:r.top,width:r.width,height:r.height},W:c.width/c._d,H:c.height/c._d}},
  migrations:[['migrateLegacyHeadSelectors',migrateLegacyHeadSelectors],['migrateHeadPresetWidgets',migrateHeadPresetWidgets],
    ['migrateUiShowTimeline',migrateUiShowTimeline],['migrateUiConsolePages',migrateUiConsolePages],['migrateUiAudioPage',migrateUiAudioPage],
    ['migrateUiNoChase',migrateUiNoChase],['migrateUiOneDmxV8',migrateUiOneDmxV8],['migrateUiLaserPage',migrateUiLaserPage],
    ['migrateUiLaserScenes',migrateUiLaserScenes],['migrateUiHeadMotion',migrateUiHeadMotion],['migrateUiChase',migrateUiChase],['migrateUiLaserFx',migrateUiLaserFx],['migrateUiLightFx',migrateUiLightFx],['migrateUiTracks',migrateUiTracks],['migrateUiPageGroups',migrateUiPageGroups],['migrateUiTimelinePage',migrateUiTimelinePage],['migrateUiHeadPages',migrateUiHeadPages],['migrateUiRigConfig',migrateUiRigConfig],['migrateUiChannelTest',migrateUiChannelTest],['migrateUiAudioTrack',migrateUiAudioTrack],['migrateUiLaserTint',migrateUiLaserTint],['migrateUiLaserRotY',migrateUiLaserRotY]]};`;

function buildAppBundle(sourceDir = path.join(__dirname, 'src'), { testHooks = false } = {}) {
  const modules = appModules.map(file => {
    const filename = path.join(sourceDir, file);
    return fs.readFileSync(filename, 'utf8').trimEnd();
  });
  if (testHooks) modules.push(TEST_HOOKS.trim());

  return `(()=>{\n${modules.join('\n\n')}\n})();\n`;
}

// Browser vecchi (09/12/2026): i display Android blindati (es. ProDVX) hanno un WebView
// mai aggiornato che non capisce ?. ?? ??= ; un solo errore di sintassi e il browser
// scarta tutto app.js (si vedono solo i menu). Il file servito viene quindi riscritto
// in sintassi vecchia (LEGACY_TARGET) e gli mancano poche funzioni recenti (POLYFILLS).
// Il comportamento non cambia; i sorgenti in src/ restano scritti normalmente.
const LEGACY_TARGET = 'chrome64';
const POLYFILLS = `(()=>{
if(typeof globalThis==='undefined')window.globalThis=window;
const def=(o,k,v)=>{if(!o[k])Object.defineProperty(o,k,{value:v,writable:true,configurable:true});};
def(Object,'fromEntries',it=>{const o={};for(const [k,v] of it)o[k]=v;return o;});
def(Object,'hasOwn',(o,k)=>Object.prototype.hasOwnProperty.call(o,k));
def(Array.prototype,'flat',function(d=1){return d<1?this.slice():this.reduce((a,x)=>a.concat(Array.isArray(x)?x.flat(d-1):x),[]);});
def(Array.prototype,'flatMap',function(f,t){return this.map(f,t).flat();});
def(String.prototype,'matchAll',function*(re){const r=new RegExp(re,re.flags.includes('g')?re.flags:re.flags+'g');let m;while((m=r.exec(this))){yield m;if(!m[0])r.lastIndex++;}});
})();`;

function legacyBundle(code) {
  let esbuild;
  try { esbuild = require('esbuild'); } catch {
    console.warn('esbuild assente (npm install): app.js resta in sintassi moderna, i browser vecchi non lo caricano');
    return code;
  }
  // un errore qui e' un errore vero nei sorgenti: deve fermare la build
  const out = esbuild.transformSync(code, { loader: 'js', target: LEGACY_TARGET, charset: 'utf8', legalComments: 'inline' });
  return `${POLYFILLS}\n${out.code}`;
}

if (require.main === module) {
  const output = path.join(__dirname, 'app.js');
  fs.writeFileSync(output, legacyBundle(buildAppBundle()), 'utf8');
  console.log(`Built app.js from ${appModules.length} source modules (target ${LEGACY_TARGET}).`);
}

module.exports = { appModules, buildAppBundle, legacyBundle, LEGACY_TARGET };
