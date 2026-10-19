import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, writeFile, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

test('writes a complete five-difficulty capture with an audit report and protects existing files', async () => {
  const root = await mkdtemp(join(tmpdir(), 'maimai-capture-test-'));
  try {
    const capture = { profile: { userName: 'Test' }, pages: [0, 1, 2, 3, 4].map(difficulty => ({
      difficulty, totalCharts: 1, observations: difficulty === 3 ? [{ title: 'Test', genre: 'maimai', rowId: '',
        scores: ['100.1234%', '1,234 / 1,500'], images: ['music_dx.png', 'music_icon_ap.png'] }] : [],
    })) };
    const paths = Object.fromEntries(['capture', 'catalog', 'template'].map(name => [name, join(root, name + '.json')]));
    await writeFile(paths.capture, JSON.stringify(capture));
    await writeFile(paths.catalog, JSON.stringify([{ id: 10001, title: 'Test', type: 'DX' }]));
    await writeFile(paths.template, JSON.stringify({ userData: { userName: 'PRIVATE' }, userMusicDetailList: [], gameId: 'SDEZ' }));
    const cli = fileURLToPath(new URL('./convert-capture.mjs', import.meta.url));
    const output = join(root, 'result.json');
    const args = [cli, '--mode', 'snapshot', '--capture', paths.capture, '--catalog', paths.catalog, '--template', paths.template, '--out', output];
    const run = () => execFileSync(process.execPath, args, { stdio: 'pipe' });
    run();
    const data = JSON.parse(await readFile(output, 'utf8'));
    assert.equal(data.userMusicDetailList[0].achievement, 1001234);
    assert.equal(data.userData.userName, 'Test');
    const report = JSON.parse(await readFile(join(root, 'result_informe.json'), 'utf8'));
    assert.equal(report.captured, 1);
    assert.equal(report.pages.length, 5);
    const scoreOutput = join(root, 'scores.json');
    execFileSync(process.execPath, [cli, '--capture', paths.capture, '--catalog', paths.catalog,
      '--template', paths.template, '--out', scoreOutput]);
    const incremental = JSON.parse(await readFile(scoreOutput, 'utf8'));
    assert.equal(incremental.userMusicList[0].userMusicDetailList[0].achievement, 1001234);
    assert.equal(incremental.userData, undefined);
    assert.throws(run);
    capture.pages.pop();
    await writeFile(paths.capture, JSON.stringify(capture));
    assert.throws(() => execFileSync(process.execPath,
      [...args.slice(0, -1), join(root, 'partial.json')], { stdio: 'pipe' }));
  } finally {
    assert.equal(dirname(root), tmpdir());
    await rm(root, { recursive: true, force: true });
  }
});
