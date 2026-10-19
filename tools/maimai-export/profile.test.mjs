import test from 'node:test';
import assert from 'node:assert/strict';
const module = await import('./profile.mjs').catch(() => ({}));
const base = { gameId: 'SDEZ', userData: { userName: 'Test', playerRating: 0, highestRating: 0,
  playCount: 1, firstPlayDate: '2026-01-01', charaSlot: [1,2,3,4,5] },
  userMusicDetailList: [], userPlaylogList: [{ musicId: 9, playDate: '2026-01-01' }],
  userOption: { noteSpeed: 4, matching: 1 }, userCharacterList: [], userItemList: [] };
test('profile repair API exists', () => assert.equal(typeof module.repairProfile, 'function'));
test('restores observed rating and settings while preserving existing history and unknown fields', () => {
  const result = module.repairProfile(base, { gameId: 'SDEZ', userMusicDetailList: [{ musicId: 1, level: 2, achievement: 990000 }] },
    { profile: { userName: 'Test', rating: '13278', totalPlayCount: 466 },
      gameOptions: { selects: [{ name: 'noteSpeed', value: '24' }, { name: 'unknown', value: '9' }] } }, []);
  assert.equal(result.data.userData.playerRating, 13278);
  assert.equal(result.data.userData.highestRating, 13278);
  assert.equal(result.data.userData.playCount, 466);
  assert.deepEqual(result.data.userPlaylogList, base.userPlaylogList);
  assert.equal(result.data.userOption.noteSpeed, 24);
  assert.equal(result.data.userOption.matching, 1);
  assert.equal(result.data.userOption.unknown, undefined);
  assert.equal(base.userData.playerRating, 0);
});
test('never imports another profile or converts malformed data into zeros', () => {
  assert.throws(() => module.repairProfile(base, { userMusicDetailList: [] }, { profile: { userName: 'Other', rating: '5' } }, []));
  assert.throws(() => module.repairProfile(base, { userMusicDetailList: [] }, { profile: { userName: 'Test', rating: '' } }, []));
});
test('matches character variants by area and refuses to replace an incomplete five-person party', () => {
  const research = { profile: { userName: 'Test', rating: '100' }, characterLists: [{ owned: [
    { name: 'Character', genre: 'Area B', level: 50, awakening: 2, image: 'image.png' }],
    party: [{ image: 'image.png' }] }] };
  const metadata = [{ kind: 'character', name: 'Character', genre: 'Area A', id: 1 },
    { kind: 'character', name: 'Character', genre: 'Area B', id: 2 }];
  const { data } = module.repairProfile(base, { userMusicDetailList: [] }, research, metadata);
  assert.equal(data.userCharacterList[0].characterId, 2);
  assert.equal(data.userCharacterList[0].level, 50);
  assert.deepEqual(data.userData.charaSlot, base.userData.charaSlot);
});
test('only imports verified unlocked items and keeps stronger existing scores', () => {
  const input = structuredClone(base);
  input.userMusicDetailList = [{ musicId: 1, level: 2, achievement: 1000000 }];
  const research = { profile: { userName: 'Test', rating: '100' },
    icons: { items: [{ name: 'Owned', selected: true }, { name: 'Locked', locked: true }] } };
  const { data } = module.repairProfile(input, { userMusicDetailList: [{ musicId: 1, level: 2, achievement: 900000 }] }, research,
    [{ kind: 'icon', name: 'Owned', id: 3 }, { kind: 'icon', name: 'Locked', id: 4 }]);
  assert.equal(data.userData.iconId, 3);
  assert.deepEqual(data.userItemList, [{ itemKind: 3, itemId: 3, stock: 1, isValid: true }]);
  assert.equal(data.userMusicDetailList[0].achievement, 1000000);
});
test('resolves cosmetic variants using their visible collection group', () => {
  const { data } = module.repairProfile(base, { userMusicDetailList: [] },
    { profile: { userName: 'Test', rating: '100' }, icons: { items: [{ name: 'Name', group: 'Area A' }] } },
    [{ kind: 'icon', name: 'Name', genre: 'Area A', id: 1 }, { kind: 'icon', name: 'Name', genre: 'Area B', id: 2 }]);
  assert.equal(data.userItemList[0].itemId, 1);
});
test('SYNC status never replaces a stronger Full Sync DX record when merging', () => {
  for (const [oldStatus, incomingStatus, expected] of [[5,4,4],[4,5,4],[5,1,1],[0,5,5]]) {
    const input = structuredClone(base);
    input.userMusicDetailList = [{ musicId: 1, level: 2, syncStatus: oldStatus }];
    const result = module.repairProfile(input, { userMusicDetailList: [{ musicId: 1, level: 2, syncStatus: incomingStatus }] },
      { profile: { userName: 'Test', rating: '100' } }, []);
    assert.equal(result.data.userMusicDetailList[0].syncStatus, expected);
  }
});
test('preserves extNum1 because NET does not expose that field', () => {
  const input = structuredClone(base);
  input.userMusicDetailList = [{ musicId: 1, level: 2, achievement: 900000, extNum1: 17 }];
  const { data } = module.repairProfile(input, { userMusicDetailList: [{ musicId: 1, level: 2, achievement: 990000, extNum1: 0 }] },
    { profile: { userName: 'Test', rating: '100' } }, []);
  assert.equal(data.userMusicDetailList[0].achievement, 990000);
  assert.equal(data.userMusicDetailList[0].extNum1, 17);
});
