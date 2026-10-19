import test from 'node:test';
import assert from 'node:assert/strict';
import { mergeHistory } from './history.mjs';

const observation = () => ({
  url:'https://maimaidx.jp/maimai-mobile/record/playlogDetail/?idx=40%2C1776348946',
  header:'TRACK 03　2026/04/16 23:15', summary:'12+\nSong\n97.6409%\n1,609 / 1,938',
  images:['https://maimaidx.jp/maimai-mobile/img/diff_remaster.png','https://maimaidx.jp/maimai-mobile/img/music_dx.png'],
  judgements:[['tap',[269,162,40,4,11]],['hold',[27,23,0,2,0]],['slide',[63,0,0,1,0]],['touch',[31,0,0,0,0]],['break',[5,7,0,1,0]]].map(([type,values])=>({type,values:values.map(String)})),
  rating:'13278\n(+3)', fastLate:'29\n19',
  blocks:[{label:'deluxscore',text:'1,609 / 1,938'},{label:'maxcombo',text:'176/646'},{label:'maxsync',text:'―'}],
});
const base = () => ({gameId:'SDEZ',userData:{userName:'Name',totalDeluxscore:123},userPlaylogList:[{musicId:99999,level:4,userPlayDate:'2026-10-19 07:15:23.0',maxCombo:0,achievement:0,custom:'keep'}],userMusicDetailList:[{musicId:10001,achievement:999999}]});
const catalog = [{id:10001,title:'Song',type:'DX'}];

test('imports real judgements and dates, preserving profile and baseline history',()=>{
  const source=base(), result=mergeHistory(source,[observation()],catalog);
  assert.equal(result.data.userPlaylogList.length,2);
  const row=result.data.userPlaylogList[0];
  assert.equal(row.musicId,10001);assert.equal(row.level,4);
  assert.equal(row.userPlayDate,'2026-04-16 23:15:46.0');
  assert.equal(row.achievement,976409);assert.equal(row.deluxscore,1609);
  assert.equal(row.maxCombo,176);assert.equal(row.totalCombo,646);
  assert.equal(row.tapCriticalPerfect,269);assert.equal(row.tapMiss,11);
  assert.equal(row.beforeRating,13275);assert.equal(row.afterRating,13278);
  assert.equal(row.isAllPerfect,false);assert.equal(row.isFullCombo,false);
  assert.equal(row.fastCount,29);assert.equal(row.lateCount,19);
  assert.deepEqual(result.data.userData,source.userData);
  assert.deepEqual(result.data.userMusicDetailList,source.userMusicDetailList);
  assert.deepEqual(result.data.userPlaylogList[1],source.userPlaylogList[0]);
  assert.equal(source.userPlaylogList.length,1);
});
test('refuses incomplete judgements, inconsistent combos, unknown difficulty and changed timestamps',()=>{
  for(const change of [r=>r.judgements.pop(),r=>r.judgements[0].values[0]='―',r=>r.blocks[1].text='176/645',r=>r.images=r.images.filter(i=>!i.includes('diff_')),r=>r.header='TRACK 03　2026/04/17 23:15']){
    const row=observation();change(row);assert.throws(()=>mergeHistory(base(),[row],catalog));
  }
});
test('deduplicates repeated captures and existing plays, reporting unavailable catalog songs',()=>{
  const row=observation(),unknown=observation();unknown.summary=unknown.summary.replace('Song','Unknown');
  unknown.url=unknown.url.replace('1776348946','1776348947');
  const first=mergeHistory(base(),[row,row,unknown],catalog);
  assert.equal(first.report.imported,1);assert.equal(first.report.unmatched.length,1);
  const next=mergeHistory(first.data,[row],catalog);
  assert.equal(next.data.userPlaylogList.length,2);assert.equal(next.report.imported,0);
});
test('computes FC and AP only from complete, positive note totals',()=>{
  const row=observation();row.judgements.forEach(r=>r.values=['0','0','0','0','0']);
  assert.throws(()=>mergeHistory(base(),[row],catalog));
  row.judgements[0].values[0]='646';row.blocks[1].text='646/646';
  const log=mergeHistory(base(),[row],catalog).data.userPlaylogList[0];
  assert.equal(log.isFullCombo,true);assert.equal(log.isAllPerfect,true);
});
test('accepts the blank touch row only on Standard charts',()=>{
  const row=observation();row.images[1]=row.images[1].replace('music_dx','music_standard');
  row.judgements.find(j=>j.type==='touch').values=['　','','','',''];
  row.blocks[1].text='176/615';
  const result=mergeHistory(base(),[row],[{id:1,title:'Song',type:'STD'}]);
  assert.equal(result.data.userPlaylogList[0].touchMiss,0);
  row.images[1]=row.images[1].replace('music_standard','music_dx');
  assert.throws(()=>mergeHistory(base(),[row],catalog));
});
test('restores DX total only from a verified matching account observation',()=>{
  const totals={url:'https://maimaidx.jp/maimai-mobile/ranking/totalDeluxeScore/',userName:'Name',totalDeluxscore:707714};
  const result=mergeHistory(base(),[observation()],catalog,totals);
  assert.equal(result.data.userData.totalDeluxscore,707714);
  for(const changed of [{...totals,userName:'Other'},{...totals,totalDeluxscore:-1},{...totals,url:'https://example.com/'}]){
    assert.throws(()=>mergeHistory(base(),[observation()],catalog,changed));
  }
});
test('recognizes the NET plus badge filenames',()=>{
  for(const [image,field,expected] of [['fcplus','comboStatus',2],['applus','comboStatus',4],['fsplus','syncStatus',2],['fsd','syncStatus',3],['fsdplus','syncStatus',4]]){
    const row=observation();row.images.push(`https://maimaidx.jp/maimai-mobile/img/playlog/${image}.png?ver=1.70`);
    assert.equal(mergeHistory(base(),[row],catalog).data.userPlaylogList[0][field],expected);
  }
});
test('uses a complete neutral playlog schema when the base history is empty',()=>{
  const source=base();source.userPlaylogList=[];
  const row=mergeHistory(source,[observation()],catalog).data.userPlaylogList[0];
  assert.equal(row.version,0);assert.equal(row.isFreedomMode,false);
  assert.equal(row.placeName,'');assert.equal(row.characterId1,0);
  assert.equal(row.totalSync,0);assert.equal(row.loginDate,0);
  assert.equal(row.maxCombo,176);assert.equal(row.isAllPerfect,false);
});
