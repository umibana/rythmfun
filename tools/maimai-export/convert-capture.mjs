import { readFile, writeFile, access } from 'node:fs/promises';
import { resolve, basename, dirname, join } from 'node:path';
import './core.js';

const args = process.argv.slice(2);
const options = {};
for (let index = 0; index < args.length; index += 2) {
  if (!['--capture', '--catalog', '--template', '--out', '--mode'].includes(args[index]) || !args[index + 1]) {
    throw new Error('Uso: node convert-capture.mjs --capture captura.json --catalog catalog.json --template export.json --out salida.json');
  }
  options[args[index].slice(2)] = args[index] === '--mode' ? args[index + 1] : resolve(args[index + 1]);
}
if (['capture', 'catalog', 'template', 'out'].some(key => !options[key])) throw new Error('Faltan argumentos.');
if (options.mode && !['scores', 'snapshot'].includes(options.mode)) throw new Error('--mode debe ser scores o snapshot.');
if (!options.out.toLowerCase().endsWith('.json')) throw new Error('La salida debe terminar en .json.');
const reportPath = join(dirname(options.out), basename(options.out).slice(0, -5) + '_informe.json');
for (const file of [options.out, reportPath]) {
  try { await access(file); }
  catch (error) { if (error.code === 'ENOENT') continue; throw error; }
  throw new Error(`El archivo ya existe; elige otro nombre: ${file}`);
}
const json = async file => JSON.parse((await readFile(file, 'utf8')).replace(/^\uFEFF/, ''));
const capture = await json(options.capture);
if (!Array.isArray(capture.pages) || capture.pages.length !== 5
  || new Set(capture.pages.map(page => page.difficulty)).size !== 5
  || capture.pages.some(page => !Number.isInteger(page.difficulty) || page.difficulty < 0 || page.difficulty > 4
    || !Number.isInteger(page.totalCharts) || page.totalCharts < 1
    || !Array.isArray(page.observations) || page.observations.length > page.totalCharts)) {
  throw new Error('La captura debe contener las cinco dificultades completas.');
}
const rows = capture.pages.flatMap(page => MaimaiExport.parseObservedRows(page.observations, page.difficulty));
const catalog = await json(options.catalog);
const result = MaimaiExport.convert(rows, catalog, await json(options.template), capture.profile?.userName);
if (!result.report.exported) throw new Error('No hay puntuaciones exportables; no se generó un perfil vacío.');
result.report.capturedAt = capture.capturedAt || null;
result.report.profileObserved = capture.profile;
result.report.pages = capture.pages.map(page => ({ difficulty: page.difficulty,
  totalCharts: page.totalCharts, played: page.observations.length }));
result.report.catalogSongs = catalog.length;
result.report.rawRows = rows;
result.report.importMode = options.mode || 'scores';
if (options.mode === 'snapshot') result.report.notes.push('SNAPSHOT DE DIAGNÓSTICO: no importar como un perfil completo; los campos no extraídos están vacíos.');
await writeFile(reportPath, JSON.stringify(result.report, null, 2), { encoding: 'utf8', flag: 'wx' });
const payload = options.mode === 'snapshot' ? result.data : MaimaiExport.incrementalImport(result.data);
await writeFile(options.out, JSON.stringify(payload, null, 2), { encoding: 'utf8', flag: 'wx' });
console.log(JSON.stringify({ output: options.out, report: reportPath, captured: rows.length,
  exported: result.report.exported, unmatched: result.report.unmatched.length,
  ambiguous: result.report.ambiguous.length, missingDxScore: result.report.missingDxScore }, null, 2));
