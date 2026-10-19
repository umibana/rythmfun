import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import vm from 'node:vm';

const filename = new URL('./core.js', import.meta.url);
const context = vm.createContext({});
if (existsSync(filename)) vm.runInContext(readFileSync(filename, 'utf8'), context);
const api = context.MaimaiExport;
const plain = value => JSON.parse(JSON.stringify(value));
const catalog = [
  { id: 181, title: '君の知らない物語', genre: 'POPS＆アニメ', type: 'STD' },
  { id: 10181, title: '君の知らない物語', genre: 'POPS＆アニメ', type: 'DX' },
];
const row = overrides => ({ title: '君の知らない物語', type: 'DX', difficulty: 3,
  achievement: '100.5000%', dxScore: 1234, combo: 'app', sync: 'fsdp', ...overrides });
const template = { userData: { userName: 'OLD', playerRating: 12345, isNetMember: 1 },
  userOption: { speed: 7, flag: true }, userExtend: { accessCode: 'SECRET' },
  userMusicDetailList: [{ musicId: 99999 }], userPlaylogList: [{ private: true }],
  userCharacterList: [{ characterId: 1 }], gameId: 'SDEZ' };

test('standalone conversion API exists', () => assert.equal(typeof api?.convert, 'function'));
test('matches STD and DX separately and preserves exact integer achievement', () => {
  const result = api.convert([row({}), row({ type: 'STD', achievement: '99.9999%' })], catalog, template, 'ＬＯＳＴ');
  assert.deepEqual(plain(result.data.userMusicDetailList), [
    { musicId: 181, level: 3, achievement: 999999, deluxscoreMax: 1234,
      comboStatus: 4, syncStatus: 4, scoreRank: 11, playCount: 0, extNum1: 0 },
    { musicId: 10181, level: 3, achievement: 1005000, deluxscoreMax: 1234,
      comboStatus: 4, syncStatus: 4, scoreRank: 13, playCount: 0, extNum1: 0 },
  ]);
});
test('does not leak template identity, settings or history into extracted account', () => {
  const { data } = api.convert([row({})], catalog, template, 'ＬＯＳＴ');
  assert.equal(data.userData.userName, 'ＬＯＳＴ');
  assert.equal(data.userData.playerRating, 0);
  assert.equal(data.userExtend.accessCode, '');
  assert.deepEqual(plain(data.userPlaylogList), []);
  assert.deepEqual(plain(data.userCharacterList), []);
  assert.deepEqual(plain(data.userOption), { speed: 0, flag: false });
  assert.equal(template.userData.userName, 'OLD');
  assert.equal(data.gameId, 'SDEZ');
});
test('reports unknown and ambiguous songs instead of assigning arbitrary IDs', () => {
  const result = api.convert([row({ title: 'Unknown' }), row({})],
    [...catalog, { ...catalog[1], id: 10182 }], template, 'Test');
  assert.equal(result.data.userMusicDetailList.length, 0);
  assert.equal(result.report.unmatched.length, 1);
  assert.equal(result.report.ambiguous.length, 1);
});
test('rejects malformed score values, unavailable types, difficulties, and duplicates', () => {
  for (const override of [{ achievement: '101.0001%' }, { achievement: '99.12345%' },
    { achievement: '' }, { type: '???' }, { difficulty: 5 }, { dxScore: -1 },
    { combo: 'new-status' }, { sync: 'new-status' }]) {
    assert.throws(() => api.convert([row(override)], catalog, template, 'Test'));
  }
  assert.throws(() => api.convert([row({}), row({})], catalog, template, 'Test'), /duplic/i);
});
test('calculates all AquaDX rank boundaries without rounding percentages', () => {
  const boundaries = ['0', '50', '60', '70', '75', '80', '90', '94', '97', '98', '99', '99.5', '100', '100.5'];
  boundaries.forEach((achievement, scoreRank) => {
    const { data } = api.convert([row({ achievement })], catalog, template, 'Test');
    assert.equal(data.userMusicDetailList[0].scoreRank, scoreRank);
  });
});
test('normalizes Unicode and whitespace but preserves meaningful punctuation', () => {
  const result = api.convert([row({ title: 'Ａ Song　 Name', type: 'STD' })],
    [{ id: 1, title: 'A Song Name', type: 'STD' }], template, 'Test');
  assert.equal(result.data.userMusicDetailList[0].musicId, 1);
});
test('keeps zeros for real zero scores and documents fields unavailable from NET', () => {
  const result = api.convert([row({ achievement: '0.0000%', dxScore: null, combo: '', sync: '' })], catalog, template, 'Test');
  assert.equal(result.data.userMusicDetailList[0].achievement, 0);
  assert.equal(result.data.userMusicDetailList[0].deluxscoreMax, 0);
  assert.ok(result.report.unavailable.includes('playCount'));
  assert.ok(result.report.unavailable.includes('userPlaylogList'));
  assert.equal(result.report.missingDxScore, 1);
});
test('allows the theoretical 101 percent maximum', () => {
  const { data } = api.convert([row({ achievement: '101.0000%' })], catalog, template, 'Test');
  assert.equal(data.userMusicDetailList[0].achievement, 1010000);
});
test('parses captured DOM observations using the same status and score rules as the browser collector', () => {
  assert.equal(typeof api.parseObservedRows, 'function');
  const parsed = api.parseObservedRows([{ title: 'Fixture', rowId: '', genre: 'maimai',
    scores: ['99.1581%', '1,585 / 1,887'], images: ['music_dx.png',
      'music_icon_applus.png?ver=1.70', 'music_icon_fdxplus.png?ver=1.70', 'music_icon_ss.png'] }], 3);
  assert.deepEqual(plain(parsed), [{ title: 'Fixture', genre: 'maimai', type: 'DX', difficulty: 3,
    achievement: '99.1581%', dxScore: 1585, combo: 'app', sync: 'fsdp' }]);
});
test('score import uses the incremental shape recognized by AquaNet without profile replacement', () => {
  assert.equal(typeof api.incrementalImport, 'function');
  const { data } = api.convert([row({})], catalog, template, 'Test');
  const payload = api.incrementalImport(data);
  const maybeUserMusicList = payload.userMusicList || payload;
  assert.ok(Array.isArray(maybeUserMusicList) && maybeUserMusicList.every(it => Array.isArray(it?.userMusicDetailList)));
  assert.equal(maybeUserMusicList.flatMap(it => it.userMusicDetailList).length, 1);
  assert.equal(payload.userData, undefined);
  assert.equal(payload.userOption, undefined);
});
