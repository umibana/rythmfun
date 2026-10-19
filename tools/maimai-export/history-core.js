/* Shared browser/Node conversion engine. */
(() => {
const { convert, emptySchema, normalize } = globalThis.MaimaiExport;
const noteTypes = ['tap','hold','slide','touch','break'];
const judgments = ['CriticalPerfect','Perfect','Great','Good','Miss'];
const number = value => {
  const text = String(value ?? '').replace(/,/g,'').trim();
  if (!/^\d+$/.test(text) || !Number.isSafeInteger(Number(text))) throw new Error(`Número no verificado: ${value}`);
  return Number(text);
};
const pair = value => {
  const match = String(value).match(/^([\d,]+)\s*\/\s*([\d,]+)$/);
  if (!match) throw new Error(`Par no verificado: ${value}`);
  const result = match.slice(1).map(number);
  if (result[0]>result[1]) throw new Error(`Valor superior al total: ${value}`);
  return result;
};
const key = row => `${row.musicId}:${row.level}:${row.userPlayDate}`;

/** Real recent plays only; never expands best scores into invented play history. */
function mergeHistory(base, observations, catalog, verifiedTotals) {
  if (base?.gameId !== 'SDEZ' || !base.userData || !Array.isArray(base.userPlaylogList) || !Array.isArray(observations)) {
    throw new Error('Se necesita un perfil AquaDX y observaciones del historial.');
  }
  const data = structuredClone(base);
  const report = { captured:observations.length, imported:0, duplicates:0, unmatched:[], ambiguous:[],
    notes:[
      'Historial parcial: solo partidas reales disponibles en NET, no toda la vida de la cuenta.',
      'Las estadísticas de AquaDX se calculan sobre el historial importado, no sobre los mejores scores.',
      'Fechas conservadas en la hora japonesa de NET; los segundos se verifican contra el timestamp de la URL visible.',
      'Los campos no visibles del protocolo usan valores neutros de esquema; no se copian los valores de otra partida.',
      'No se importan lugar, compañeros, personajes históricos, versión del juego ni modalidad de las partidas.',
    ] };
  if (verifiedTotals) {
    if (!verifiedTotals.userName || normalize(verifiedTotals.userName)!==normalize(base.userData.userName)
      || verifiedTotals.url!=='https://maimaidx.jp/maimai-mobile/ranking/totalDeluxeScore/') {
      throw new Error('El total DX no corresponde a una observación verificada de esta cuenta.');
    }
    data.userData.totalDeluxscore=number(verifiedTotals.totalDeluxscore);
    report.totalDeluxscoreSource=verifiedTotals.url;
    report.notes.push('totalDeluxscore se obtuvo del total actual mostrado por NET; no se calcula a partir de capturas parciales.');
  } else report.notes.push('No cambia totalDeluxscore: no se proporcionó el total observado de la cuenta.');
  const seen = new Set(data.userPlaylogList.map(key));
  // Neutral field types verified against the AquaDX maimai2 export contract.
  const playlogSchema = {
    "achievement": 0,
    "afterDeluxRating": 0,
    "afterGrade": 0,
    "afterGradeRank": 0,
    "afterRating": 0,
    "beforeDeluxRating": 0,
    "beforeGrade": 0,
    "beforeRating": 0,
    "breakCriticalPerfect": 0,
    "breakGood": 0,
    "breakGreat": 0,
    "breakMiss": 0,
    "breakPerfect": 0,
    "characterAwakening1": 0,
    "characterAwakening2": 0,
    "characterAwakening3": 0,
    "characterAwakening4": 0,
    "characterAwakening5": 0,
    "characterId1": 0,
    "characterId2": 0,
    "characterId3": 0,
    "characterId4": 0,
    "characterId5": 0,
    "characterLevel1": 0,
    "characterLevel2": 0,
    "characterLevel3": 0,
    "characterLevel4": 0,
    "characterLevel5": 0,
    "comboStatus": 0,
    "deluxscore": 0,
    "extBool1": false,
    "extBool2": false,
    "extBool3": false,
    "extNum1": 0,
    "extNum2": 0,
    "extNum4": 0,
    "fastCount": 0,
    "holdCriticalPerfect": 0,
    "holdGood": 0,
    "holdGreat": 0,
    "holdMiss": 0,
    "holdPerfect": 0,
    "isAchieveNewRecord": false,
    "isAllPerfect": false,
    "isBreak": false,
    "isClear": false,
    "isCriticalDisp": false,
    "isDeluxscoreNewRecord": false,
    "isEventMode": false,
    "isFastLateDisp": false,
    "isFreedomMode": false,
    "isFullCombo": false,
    "isHold": false,
    "isNewFree": false,
    "isPlayTutorial": false,
    "isSlide": false,
    "isTap": false,
    "isTouch": false,
    "lateCount": 0,
    "level": 0,
    "loginDate": 0,
    "maxCombo": 0,
    "maxSync": 0,
    "musicId": 0,
    "orderId": 0,
    "placeId": 0,
    "placeName": "",
    "playDate": "",
    "playMode": 0,
    "playedMusicLevel1": 0,
    "playedMusicLevel2": 0,
    "playedMusicLevel3": 0,
    "playedUserId1": 0,
    "playedUserId2": 0,
    "playedUserId3": 0,
    "playedUserName1": "",
    "playedUserName2": "",
    "playedUserName3": "",
    "playerNum": 0,
    "playlogId": 0,
    "scoreRank": 0,
    "slideCriticalPerfect": 0,
    "slideGood": 0,
    "slideGreat": 0,
    "slideMiss": 0,
    "slidePerfect": 0,
    "syncStatus": 0,
    "tapCriticalPerfect": 0,
    "tapGood": 0,
    "tapGreat": 0,
    "tapMiss": 0,
    "tapPerfect": 0,
    "totalCombo": 0,
    "totalSync": 0,
    "touchCriticalPerfect": 0,
    "touchGood": 0,
    "touchGreat": 0,
    "touchMiss": 0,
    "touchPerfect": 0,
    "trackNo": 0,
    "trialPlayAchievement": 0,
    "type": 0,
    "userPlayDate": "",
    "version": 0,
    "vsMode": 0,
    "vsRank": 0,
    "vsStatus": 0,
    "vsUserAchievement": 0,
    "vsUserGradeRank": 0,
    "vsUserName": "",
    "vsUserRating": 0
  };
  const template = { ...playlogSchema, ...(base.userPlaylogList[0] || {}) };
  const schema = { gameId:'SDEZ', userData:{userName:''}, userMusicDetailList:[] };
  for (const observed of observations) {
    const header = normalize(observed.header).match(/^TRACK (\d+) (\d{4})\/(\d\d)\/(\d\d) (\d\d):(\d\d)$/);
    if (!header) throw new Error('Fecha/track no verificados.');
    const url = new URL(observed.url);
    if (url.origin!=='https://maimaidx.jp' || url.pathname!=='/maimai-mobile/record/playlogDetail/') throw new Error('Origen no verificado.');
    const timestamp = url.searchParams.get('idx')?.match(/^\d+,(\d+)$/)?.[1];
    if (!timestamp) throw new Error('Falta timestamp visible.');
    const instant = new Date(number(timestamp)*1000);
    const parts = Object.fromEntries(new Intl.DateTimeFormat('en-GB',{timeZone:'Asia/Tokyo',year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).formatToParts(instant).map(p=>[p.type,p.value]));
    const date = `${parts.year}-${parts.month}-${parts.day}`;
    if (`${date} ${parts.hour}:${parts.minute}` !== `${header[2]}-${header[3]}-${header[4]} ${header[5]}:${header[6]}`) throw new Error('Fecha y timestamp no coinciden.');
    const lines = observed.summary?.split('\n').map(s=>s.trim()).filter(Boolean) || [];
    const images = observed.images || [];
    const difficultyNames = ['basic','advanced','expert','master','remaster'];
    const diff = images.map(src=>src.match(/\/diff_(\w+)\.png(?:\?|$)/)?.[1]).filter(Boolean);
    if (diff.length!==1 || !difficultyNames.includes(diff[0])) throw new Error('Dificultad no verificada.');
    const types = images.filter(src=>/\/music_(dx|standard)\.png(?:\?|$)/.test(src));
    if (types.length!==1) throw new Error('Tipo STD/DX no verificado.');
    const type = types[0].includes('music_dx.') ? 'DX' : 'STD';
    const title = lines[1];
    const dx = pair(observed.blocks?.find(block=>block.label==='deluxscore')?.text);
    const combo = pair(observed.blocks?.find(block=>block.label==='maxcombo')?.text);
    const row = emptySchema(template);
    let noteTotal = 0, errors = 0;
    if (observed.judgements?.length!==5 || new Set(observed.judgements.map(j=>j.type)).size!==5) throw new Error('Tabla de juicios incompleta.');
    for (const note of noteTypes) {
      const entry = observed.judgements.find(j=>j.type===note);
      if (!entry || entry.values.length!==5) throw new Error('Faltan juicios.');
      // Standard charts have no touch notes; NET renders that entire row blank.
      const values = note==='touch' && type==='STD' && entry.values.every(v=>!String(v).trim()) ? [0,0,0,0,0] : entry.values.map(number);
      const total = values.reduce((a,b)=>a+b,0);
      judgments.forEach((judgment,i)=>{row[note+judgment]=values[i];});
      row['is'+note[0].toUpperCase()+note.slice(1)] = total>0;
      noteTotal += total;
      errors += values[2]+values[3]+values[4];
    }
    if (!noteTotal || noteTotal!==combo[1]) throw new Error('El total de notas no coincide con el combo.');
    const rating = normalize(observed.rating).match(/^(\d+) \(([+-]\d+)\)$/);
    const fastLate = observed.fastLate?.trim().split(/\s+/).map(number);
    if (!rating || !fastLate || fastLate.length!==2) throw new Error('Rating/Fast/Late incompletos.');
    const icon = name=>images.some(src=>new RegExp(`/playlog/${name}\\.png(?:\\?|$)`).test(src));
    const comboAliases = {applus:'app',app:'app',ap:'ap',fcplus:'fcp',fcp:'fcp',fc:'fc'};
    const comboStatus = comboAliases[Object.keys(comboAliases).find(icon)] || '';
    const syncAliases = {fsplus:'fsp',fs: 'fs', fsp:'fsp', fsd:'fsd',fsdplus:'fsdp',fdx:'fsd', fdxp:'fsdp', sync:'sync'};
    const syncStatus = Object.keys(syncAliases).find(icon);
    const converted = convert([{title,type,difficulty:difficultyNames.indexOf(diff[0]),achievement:lines[2],dxScore:dx[0],combo:comboStatus,sync:syncAliases[syncStatus]||''}],catalog,schema,base.userData.userName);
    if (converted.report.unmatched.length) {report.unmatched.push({title,date});continue;}
    if (converted.report.ambiguous.length) {report.ambiguous.push({title,date});continue;}
    const score = converted.data.userMusicDetailList[0];
    Object.assign(row,{musicId:score.musicId,level:score.level,achievement:score.achievement,deluxscore:dx[0],scoreRank:score.scoreRank,
      comboStatus:score.comboStatus,syncStatus:score.syncStatus,maxCombo:combo[0],totalCombo:combo[1],
      userPlayDate:`${date} ${parts.hour}:${parts.minute}:${parts.second}.0`,playDate:date,trackNo:number(header[1]),
      beforeRating:number(rating[1])-Number(rating[2]),afterRating:number(rating[1]),fastCount:fastLate[0],lateCount:fastLate[1],
      isFullCombo:combo[0]===combo[1],isAllPerfect:errors===0,isCriticalDisp:true,isFastLateDisp:true,
      // A timestamp is a stable source play identifier, independent of local DB IDs.
      playlogId:number(timestamp),orderId:0,
    });
    if (row.beforeRating<0) throw new Error('Rating anterior fuera de rango.');
    const maxSync = observed.blocks.find(block=>block.label==='maxsync')?.text;
    if (maxSync && maxSync!=='―') [row.maxSync,row.totalSync]=pair(maxSync);
    if (seen.has(key(row))) {report.duplicates++;continue;}
    seen.add(key(row));data.userPlaylogList.push(row);report.imported++;
  }
  data.userPlaylogList.sort((a,b)=>a.userPlayDate.localeCompare(b.userPlayDate));
  report.totalHistory = data.userPlaylogList.length;
  return {data,report};
}

Object.assign(globalThis.MaimaiExport, { mergeHistory });
})();
