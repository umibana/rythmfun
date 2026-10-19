import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import vm from 'node:vm';
import './core.js';
import './profile-core.js';
import './history-core.js';
import {convertMaimai} from '../../src/js/maimai.js';

test('the launcher loads the same conversion engine without Node or module imports',async()=>{
  const context=vm.createContext({structuredClone,URL,Intl,Date,console});
  for(const file of ['core.js','profile-core.js','history-core.js']){
    vm.runInContext(await readFile(new URL(file,import.meta.url),'utf8'),context);
  }
  assert.equal(typeof context.MaimaiExport.convert,'function');
  assert.equal(typeof context.MaimaiExport.repairProfile,'function');
  assert.equal(typeof context.MaimaiExport.mergeHistory,'function');
});
test('the remote window has only the capture submission permission',async()=>{
  const capability=JSON.parse(await readFile(new URL('../../src-tauri/capabilities/maimai-net.json',import.meta.url),'utf8'));
  assert.deepEqual(capability.windows,['maimai-net']);
  assert.deepEqual(capability.permissions,['allow-maimai-submit']);
  assert.equal(capability.local,false);
  assert.deepEqual(capability.remote.urls,['https://maimaidx.jp/maimai-mobile/*']);
});
const song={id:10001,title:'Song',type:'DX'};
const captured={userName:'Name',rows:[{title:'Song',type:'DX',difficulty:3,achievement:'99.1234%',dxScore:1234,combo:'fc',sync:''}],
  research:{profile:{userName:'Name',rating:'13278'}},history:[],totals:{userName:'Name',url:'https://maimaidx.jp/maimai-mobile/ranking/totalDeluxeScore/',totalDeluxscore:707714}};
test('launcher score mode emits only the supported incremental contract',()=>{
  const result=JSON.parse(convertMaimai(JSON.stringify({base:null,catalog:[song],metadata:[]}),JSON.stringify(captured)));
  const data=JSON.parse(result.data);
  assert.deepEqual(Object.keys(data),['userMusicList']);
  assert.equal(data.userMusicList[0].userMusicDetailList[0].achievement,991234);
  assert.equal(result.summary.rating,null);assert.equal(result.summary.scoreRecords,1);
});
test('launcher full profile combines verified sections and refuses another account',()=>{
  const base={gameId:'SDEZ',userData:{userName:'Name',playerRating:0,custom:'keep'},userPlaylogList:[],userMusicDetailList:[],userGeneralDataList:[{custom:'keep'}]};
  const context={base,catalog:[song],metadata:[]};
  const result=JSON.parse(convertMaimai(JSON.stringify(context),JSON.stringify(captured)));
  const data=JSON.parse(result.data);
  assert.equal(data.userData.playerRating,13278);assert.equal(data.userData.totalDeluxscore,707714);
  assert.equal(data.userData.custom,'keep');assert.deepEqual(data.userGeneralDataList,base.userGeneralDataList);
  assert.deepEqual(data.userPlaylogList,[]);
  context.base.userData.userName='Other';
  assert.throws(()=>convertMaimai(JSON.stringify(context),JSON.stringify(captured)),/no coincide/);
});
