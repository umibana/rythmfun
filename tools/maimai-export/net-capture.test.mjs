import test from 'node:test';
import assert from 'node:assert/strict';
import './net-capture.js';
test('capture requests stay on NET and only request observed play IDs',()=>{
  const {detailUrl,safeUrl}=globalThis.RythmMaimaiNet;
  assert.equal(detailUrl('/maimai-mobile/record/playlogDetail/','40,1776348946'),'https://maimaidx.jp/maimai-mobile/record/playlogDetail/?idx=40%2C1776348946');
  for(const path of ['https://example.com/maimai-mobile/home/','//example.com/','/maimai-mobile/../login','/other/']) assert.throws(()=>safeUrl(path));
  assert.throws(()=>detailUrl('/maimai-mobile/record/playlogDetail/','bad'));
  assert.throws(()=>detailUrl('/maimai-mobile/home/','40,1776348946'));
});
