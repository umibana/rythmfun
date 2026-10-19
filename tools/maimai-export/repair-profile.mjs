import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { repairProfile } from './profile.mjs';

const args = process.argv.slice(2), options = {};
for (let index=0; index<args.length; index+=2) {
  if (!['--base', '--scores', '--research', '--metadata', '--out'].includes(args[index]) || !args[index+1]) {
    throw new Error('Uso: node repair-profile.mjs --base export-original.json --scores scores-snapshot.json --research observaciones.json --metadata item-metadata.json --out perfil-reparado.json');
  }
  options[args[index].slice(2)] = resolve(args[index+1]);
}
if (['base','scores','research','metadata','out'].some(key=>!options[key])) throw new Error('Faltan argumentos.');
if (!options.out.toLowerCase().endsWith('.json')) throw new Error('La salida debe terminar en .json.');
const read = async path=>JSON.parse((await readFile(path,'utf8')).replace(/^\uFEFF/,''));
const result = repairProfile(await read(options.base), await read(options.scores), await read(options.research), await read(options.metadata));
const reportPath = options.out.slice(0,-5)+'_informe.json';
await writeFile(options.out, JSON.stringify(result.data,null,2), {encoding:'utf8',flag:'wx'});
await writeFile(reportPath, JSON.stringify(result.report,null,2), {encoding:'utf8',flag:'wx'});
console.log(JSON.stringify({output:options.out,report:reportPath,rating:result.data.userData.playerRating,
  characters:result.report.characters,items:result.report.items,scoreRecords:result.report.totalScoreRecords,
  unmatched:result.report.unmatched.length,ambiguous:result.report.ambiguous.length},null,2));
