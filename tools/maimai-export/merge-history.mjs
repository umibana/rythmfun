import { readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { mergeHistory } from './history.mjs';

const args=process.argv.slice(2), options={};
for(let i=0;i<args.length;i+=2){
  if(!['--base','--history','--catalog','--totals','--out'].includes(args[i])||!args[i+1]) throw new Error('Uso: node merge-history.mjs --base perfil.json --history detalles.json --catalog catalog.json [--totals totales.json] --out perfil-con-historial.json');
  options[args[i].slice(2)]=resolve(args[i+1]);
}
if(['base','history','catalog','out'].some(key=>!options[key])) throw new Error('Faltan argumentos.');
if(!options.out.toLowerCase().endsWith('.json')) throw new Error('La salida debe terminar en .json.');
const read=async path=>JSON.parse((await readFile(path,'utf8')).replace(/^\uFEFF/,''));
const result=mergeHistory(await read(options.base),await read(options.history),await read(options.catalog),options.totals?await read(options.totals):undefined);
const reportPath=options.out.slice(0,-5)+'_informe.json';
await writeFile(options.out,JSON.stringify(result.data,null,2),{encoding:'utf8',flag:'wx'});
await writeFile(reportPath,JSON.stringify(result.report,null,2),{encoding:'utf8',flag:'wx'});
console.log(JSON.stringify({output:options.out,report:reportPath,...result.report},null,2));
