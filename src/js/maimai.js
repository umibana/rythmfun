// The shared, audited conversion scripts are copied explicitly by Trunk.
const sessions=new Map();
export function rememberMaimai(path,context){sessions.set(path,context);}
export function recallMaimai(path){return sessions.get(path)??null;}
export function convertMaimai(contextJson,captureJson){
  const context=JSON.parse(contextJson),capture=JSON.parse(captureJson);
  const engine=globalThis.MaimaiExport;
  if(!engine?.mergeHistory)throw new Error('No se cargó el motor de exportación.');
  const schema={gameId:'SDEZ',userData:{userName:''},userMusicDetailList:[]};
  const scores=engine.convert(capture.rows,context.catalog,schema,capture.userName);
  const report={scores:scores.report,capturedAt:capture.capturedAt,mode:context.base?'profile':'scores'};
  let data;
  if(context.base){
    const profile=engine.repairProfile(context.base,scores.data,capture.research,context.metadata);
    const history=engine.mergeHistory(profile.data,capture.history,context.catalog,capture.totals);
    data=history.data;report.profile=profile.report;report.history=history.report;
  }else data=engine.incrementalImport(scores.data);
  const safe=capture.userName.replace(/[<>:"/\\|?*\u0000-\u001f]/g,'_');
  const stamp=new Date().toISOString().replace(/[:.]/g,'-');
  return JSON.stringify({data:JSON.stringify(data,null,2),report:JSON.stringify(report,null,2),
    filename:`AquaDX_maimai2_export_${safe}_${context.base?'perfil':'scores'}_${stamp}.json`,
    summary:{userName:capture.userName,scoreRecords:scores.report.exported,
      unmatched:scores.report.unmatched.length+scores.report.ambiguous.length,
      rating:data.userData?.playerRating??null,characters:data.userCharacterList?.length??0,items:data.userItemList?.length??0,
      history:report.history?.imported??0,historySkipped:(report.history?.unmatched.length??0)+(report.history?.ambiguous.length??0),
      dxScore:data.userData?.totalDeluxscore??null,
      profileWarnings:(report.profile?.unmatched.length??0)+(report.profile?.ambiguous.length??0)}});
}
