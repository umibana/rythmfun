import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

test('prepares base StreamingAssets plus options without embedding template identity', async () => {
  const root = await mkdtemp(join(tmpdir(), 'maimai-export-test-'));
  try {
    const base = join(root, 'game', 'Sinmai_Data', 'StreamingAssets', 'A000', 'music', 'music000001');
    const option = join(root, 'game', 'options', 'L100', 'music', 'music010001');
    await mkdir(base, { recursive: true });
    await mkdir(option, { recursive: true });
    const xml = (id,genreId=1,genreName='maimai') => `<?xml version="1.0"?><MusicData><name><id>${id}</id><str>A &amp; B</str></name><genreName><id>${genreId}</id><str>${genreName}</str></genreName></MusicData>`;
    await writeFile(join(base, 'Music.xml'), xml(1));
    await writeFile(join(option, 'Music.xml'), xml(10001));
    // Custom IDs overlap the official STD/DX ranges; their titles can overlap too.
    for(const [folder,id,genreId,genreName] of [['C001',9000,1,'maimai'],['C001',19000,100,'majdata'],['Custom',9001,100,'maimai'],['Custom',19001,1,'MAJDATA']]){
      const directory=join(root,'game','options',folder,'music',String(id));
      await mkdir(directory,{recursive:true});await writeFile(join(directory,'Music.xml'),xml(id,genreId,genreName));
    }
    const template = join(root, 'template.json');
    await writeFile(template, JSON.stringify({ userData: { userName: 'SECRET-NAME' },
      userExtend: { accessCode: 'SECRET-CARD' }, userMusicDetailList: [], gameId: 'SDEZ' }));
    const output = join(root, 'output');
    execFileSync(process.execPath, [fileURLToPath(new URL('./prepare.mjs', import.meta.url)),
      '--game', join(root, 'game'), '--template', template, '--out', output]);
    const catalog = JSON.parse(await readFile(join(output, 'catalog.json'), 'utf8'));
    assert.deepEqual(catalog.map(song => song.id), [1, 10001]);
    assert.equal(catalog[0].title, 'A & B');
    const script = await readFile(join(output, 'maimai-extractor.js'), 'utf8');
    assert.ok(!script.includes('SECRET-NAME') && !script.includes('SECRET-CARD'));
    new vm.Script(script);
    const html = await readFile(join(output, 'maimai-extractor.html'), 'utf8');
    assert.ok(html.includes('Copiar extractor') && html.includes('&amp;'));
  } finally {
    assert.equal(join(tmpdir(), root.slice(tmpdir().length + 1)), root);
    await rm(root, { recursive: true, force: true });
  }
});
