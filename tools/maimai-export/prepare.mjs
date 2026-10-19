import { readdir, readFile, mkdir, writeFile } from 'node:fs/promises';
import { resolve, join, dirname, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import './core.js';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const options = {};
for (let index = 0; index < args.length; index += 2) {
  if (!['--game', '--template', '--out'].includes(args[index]) || !args[index + 1]) {
    throw new Error('Uso: node prepare.mjs --game ".../Package" --template "...export.json" [--out ".../carpeta"]');
  }
  options[args[index].slice(2)] = resolve(args[index + 1]);
}
if (!options.game || !options.template) throw new Error('Debes indicar --game y --template.');

function decodeXML(text) {
  return text.replace(/&(#x[\da-f]+|#\d+|amp|lt|gt|quot|apos);/gi, (_, code) => {
    if (code[0] === '#') return String.fromCodePoint(code[1].toLowerCase() === 'x'
      ? parseInt(code.slice(2), 16) : Number(code.slice(1)));
    return { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }[code];
  });
}
async function* xmlFiles(directory) {
  let entries;
  try { entries = await readdir(directory, { withFileTypes: true }); }
  catch (error) { if (error.code === 'ENOENT') return; throw error; }
  for (const entry of entries) {
    // Never traverse links, backup folders or unrelated parts of the game installation.
    if (entry.name.toLowerCase().includes('backup')) continue;
    const path = join(directory, entry.name);
    if (entry.isDirectory()) yield* xmlFiles(path);
    else if (entry.isFile() && entry.name === 'Music.xml') yield path;
  }
}
const songs = new Map();
let scanned = 0;
for (const root of ['Sinmai_Data/StreamingAssets', 'Data', 'options']) {
  for await (const file of xmlFiles(join(options.game, root))) {
    const parts = relative(options.game, file).split(sep).map(part => part.toLowerCase());
    if (parts[0] === 'options' && parts[1] === 'c001') continue;
    scanned++;
    const xml = await readFile(file, 'utf8');
    const name = xml.match(/<name>\s*<id>(\d+)<\/id>\s*<str>([\s\S]*?)<\/str>\s*<\/name>/);
    if (!name) throw new Error(`Music.xml sin nombre/ID válido: ${file}`);
    const id = Number(name[1]);
    // Official STD/DX only. Utage and custom IDs cannot be inferred from a title.
    if (id <= 0 || id >= 20000) continue;
    const title = decodeXML(name[2]);
    const genreMatch = xml.match(/<(?:genreName|genre)>\s*<id>(\d+)<\/id>\s*<str>([\s\S]*?)<\/str>/);
    const genre = decodeXML(genreMatch?.[2] || '');
    // Majdata IDs also occupy 9000/19000, below the Utage range.
    if (Number(genreMatch?.[1]) === 100 || genre.trim().toLowerCase() === 'majdata') continue;
    const song = { id, title, genre, type: id >= 10000 ? 'DX' : 'STD' };
    const existing = songs.get(id);
    if (existing && MaimaiExport.normalize(existing.title) !== MaimaiExport.normalize(title)) {
      throw new Error(`ID ${id} con títulos diferentes en el catálogo: ${existing.title} / ${title}`);
    }
    songs.set(id, song);
  }
}
if (!songs.size) throw new Error('No encontré Music.xml oficiales dentro de Sinmai_Data/StreamingAssets/, Data/ u options/.');
const template = JSON.parse((await readFile(options.template, 'utf8')).replace(/^\uFEFF/, ''));
// Validate the schema and erase every account value before embedding it in the tool.
MaimaiExport.convert([], [...songs.values()], template, 'schema-check');
const schema = MaimaiExport.emptySchema(template);
schema.gameId = 'SDEZ';
const config = { schema, catalog: [...songs.values()].sort((a, b) => a.id - b.id), builtAt: new Date().toISOString() };
const core = await readFile(join(here, 'core.js'), 'utf8');
const collector = await readFile(join(here, 'collector.js'), 'utf8');
const script = `(async () => {\n${core}\n${collector}\nawait collectMaimai(${JSON.stringify(config)});\n})().catch(error => { console.error(error); alert(error.message); });\n`;
const escape = text => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const html = `<!doctype html>
<html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Extractor maimai · prueba independiente</title>
<style>
body{background:#0f1420;color:#edf4ff;font:17px/1.65 system-ui;margin:0;padding:36px 22px}
main{max-width:850px;margin:auto}h1{font-size:34px;line-height:1.2}small{color:#a9b8d0}
.tag{color:#80e8cc;letter-spacing:.12em;font-size:13px}.box{background:#1b2436;padding:22px;border-radius:14px;margin:22px 0}
a{color:#80e8cc}button{background:#80e8cc;color:#122132;border:0;border-radius:9px;padding:14px 22px;font:700 17px system-ui;cursor:pointer}
textarea{width:100%;box-sizing:border-box;min-height:190px;background:#0c1220;color:#dce7ff;border:1px solid #40516e;border-radius:8px;padding:12px;font:12px monospace}
li{margin:12px 0}#feedback{min-height:28px;color:#80e8cc}code{color:#a6f0dd}
</style><main>
<span class="tag">RYTHM FUN · HERRAMIENTA INDEPENDIENTE</span>
<h1>Tus puntuaciones de maimai,<br>en formato AquaDX.</h1>
<p>Usa tu sesión abierta de Helium. El código consulta únicamente maimai DX NET y genera los archivos en tu navegador.</p>
<div class="box"><strong>Importación incremental de récords</strong><br>
Exporta los récords de BASIC a Re:MASTER: logro, rango, FC/AP, FS y DX score cuando aparece.
El archivo añade récords en AquaDX sin reemplazar el perfil, las opciones ni el inventario existente.
El rating y el historial necesitan una captura adicional; no se reconstruyen a partir de los récords.
El informe conserva las filas capturadas y las canciones sin correspondencia.</div>
<ol>
<li>Abre <a href="https://maimaidx.jp/maimai-mobile/record/musicGenre/" target="_blank" rel="noreferrer">tus registros en maimai DX NET</a> en Helium y comprueba que sigues conectado.</li>
<li>Presiona el botón para copiar el extractor. En la pestaña de maimai, abre las herramientas de desarrollador con <code>F12</code> y selecciona <code>Console</code>.</li>
<li>Pega el código y pulsa <code>Enter</code>. Si Helium bloquea pegar código, revisa el archivo antes de habilitarlo manualmente. No necesitas proporcionar contraseñas ni copiar cookies.</li>
<li>Espera a que termine. Guarda los scores y el informe con los botones del panel. El archivo para importar termina en <code>_DXNET_scores.json</code>.</li>
</ol>
<button id="copy" type="button">Copiar extractor</button><p id="feedback" role="status"></p>
<details><summary>Ver el código completo</summary><textarea id="source" readonly spellcheck="false">${escape(script)}</textarea></details>
<p><small>Catálogo local: ${config.catalog.length} canciones oficiales · ${scanned} Music.xml leídos.<br>
Generado: ${escape(config.builtAt)} · El launcher y tu JSON original no se modifican.</small></p>
<script>
document.getElementById('copy').addEventListener('click', async () => {
  const source = document.getElementById('source');
  const feedback = document.getElementById('feedback');
  try {
    await navigator.clipboard.writeText(source.value);
    feedback.textContent = 'Copiado. Continúa en la consola de tu pestaña de maimai.';
  } catch {
    source.closest('details').open = true;
    source.focus(); source.select();
    feedback.textContent = 'El navegador no permitió copiar automáticamente. Pulsa Ctrl+C para copiar el código seleccionado.';
  }
});
</script></main></html>`;
const output = options.out || join(here, 'generated');
await mkdir(output, { recursive: true });
await writeFile(join(output, 'maimai-extractor.html'), html, 'utf8');
await writeFile(join(output, 'maimai-extractor.js'), script, 'utf8');
await writeFile(join(output, 'catalog.json'), JSON.stringify(config.catalog, null, 2), 'utf8');
console.log(JSON.stringify({ output, scanned, catalogSongs: songs.size,
  schemaKeys: Object.keys(schema).length, templateAccountValuesEmbedded: false }, null, 2));
