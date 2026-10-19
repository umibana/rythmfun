/* Read-only NET capture. Credentials stay in the WebView's normal cookie store. */
(() => {
  'use strict';
  const origin='https://maimaidx.jp';
  const text=e=>e?.textContent?.replace(/\s+/gu,' ').trim() || '';
  function safeUrl(path) {
    const url=new URL(path,origin);
    if(url.origin!==origin || !url.pathname.startsWith('/maimai-mobile/') || /\/(?:login|auth|error|rightLimit)(?:\/|$)/i.test(url.pathname)) throw new Error('NET devolvió una ruta no válida o la sesión caducó.');
    return url.href;
  }
  function detailUrl(action,idx) {
    const url=new URL(safeUrl(action));
    if(url.pathname!=='/maimai-mobile/record/playlogDetail/' || !/^\d+,\d+$/.test(idx||'')) throw new Error('Detalle de partida no reconocido.');
    url.searchParams.set('idx',idx);return url.href;
  }
  function collection(doc) {
    const items=[...doc.querySelectorAll('.see_through_block')].map(block=>{
      const name=block.querySelector('.p_5.f_14.break,.p_t_10.p_b_5.f_14.break,.f_14.break');
      if(!name)return null;
      return {name:text(name),group:text(block.querySelector('.block_info')),
        image:[...block.querySelectorAll('img')].map(i=>i.getAttribute('src')).find(src=>/\/(Icon|Plate|Frame|Partner)\//.test(src||'')),
        selected:block.classList.contains('collection_setting_block'),locked:!!block.querySelector('.collection_lock_img')};
    }).filter(Boolean);
    if(!items.length)throw new Error('No pude leer una colección. La estructura de NET puede haber cambiado.');
    return {items};
  }
  function titles(doc) {
    return {items:[...doc.querySelectorAll('.trophy_inner_block')].map(e=>{
      const block=e.parentElement.parentElement;
      return {name:text(e),rarity:text(block.querySelector('.block_info')),selected:block.classList.contains('collection_setting_block'),locked:!!block.querySelector('.collection_lock_img')};
    })};
  }
  function characters(doc) {
    const owned=[...doc.querySelectorAll('.see_through_block')].filter(card=>!card.classList.contains('collection_setting_block')&&card.querySelector('.collection_chara_lv_block')).map(card=>({
      name:text(card.querySelector('.p_t_10.p_b_5.f_15.break')),
      genre:text(card.closest('.town_block')?.querySelector(':scope > .t_c.f_15.f_b')),
      level:Number(text(card.querySelector('.collection_chara_lv_block')).replace('Lv','')),
      awakening:Number(text(card.querySelector('.collection_chara_awakening_block_txt'))||0),
      image:card.querySelector('img[src*="/Chara/"]')?.getAttribute('src'),
    }));
    const party=[...doc.querySelectorAll('.collection_setting_block .col5')].map(card=>({image:card.querySelector('img[src*="/Chara/"]')?.getAttribute('src')}));
    return {owned,party};
  }
  function historyDetail(doc,url) {
    const scoreBlocks=[...doc.querySelectorAll('.playlog_score_block')].map(e=>({label:e.querySelector('img')?.getAttribute('src')?.split('/').pop().split('.')[0],text:text(e)}));
    const container=[...doc.querySelectorAll('[class^="playlog_"][class$="_container"]')].find(e=>e.querySelector('.playlog_achievement_txt'));
    const heading=container?.querySelector('.basic_block.break');
    const name=[...(heading?.childNodes||[])].filter(n=>n.nodeType===3).map(n=>n.textContent).join('').trim();
    if(!name)throw new Error('No pude leer el título de una partida.');
    const rating=doc.querySelector('.playlog_rating_detail_block');
    return {url,header:text(doc.querySelector('.playlog_top_container')),
      summary:[text(doc.querySelector('.playlog_level_icon')),name,text(doc.querySelector('.playlog_achievement_txt')),scoreBlocks.find(b=>b.label==='deluxscore')?.text].join('\n'),
      images:[...doc.querySelectorAll('main img,.main_wrapper img')].map(i=>i.getAttribute('src')),
      judgements:[...doc.querySelectorAll('.playlog_notes_detail tr')].slice(1).map(row=>({type:row.querySelector('th img')?.getAttribute('src')?.split('/').pop().split('.')[0],values:[...row.querySelectorAll('td')].map(c=>text(c))})),
      rating:text(rating),fastLate:text(doc.querySelector('.playlog_fl_block')),blocks:scoreBlocks};
  }
  async function capture({fullProfile=false,signal,onProgress=()=>{},fetchPage}={}) {
    let requests=0;
    const page=async path=>{
      if(signal?.aborted)throw new Error('Extracción cancelada.');
      const url=safeUrl(path);
      if(fetchPage)return fetchPage(url);
      if(requests++)await new Promise((resolve,reject)=>{
        const stop=()=>{clearTimeout(timer);reject(new Error('Extracción cancelada.'));};
        const timer=setTimeout(()=>{signal?.removeEventListener('abort',stop);resolve();},1200);
        signal?.addEventListener('abort',stop,{once:true});if(signal?.aborted)stop();
      });
      const response=await fetch(url,{credentials:'same-origin',signal,redirect:'follow'});
      if(!response.ok)throw new Error(`NET devolvió HTTP ${response.status}.`);
      safeUrl(response.url);
      const doc=new DOMParser().parseFromString(await response.text(),'text/html');
      if(doc.querySelector('input[type="password"]'))throw new Error('Inicia sesión en NET y vuelve a extraer.');
      return doc;
    };
    onProgress('Leyendo el perfil…');
    const home=await page('/maimai-mobile/home/');
    const userName=text(home.querySelector('.name_block'));
    if(!userName)throw new Error('Inicia sesión en maimai DX NET antes de extraer.');
    const result={version:1,userName,capturedAt:new Date().toISOString(),rows:[],research:{},history:[]};
    const profile={userName,rating:text(home.querySelector('.rating_block'))};
    for(let difficulty=0;difficulty<5;difficulty++){
      onProgress(`Extrayendo scores · dificultad ${difficulty+1}/5…`);
      result.rows.push(...globalThis.MaimaiExport.parsePage(await page(`/maimai-mobile/record/musicGenre/search/?genre=99&diff=${difficulty}`),difficulty));
    }
    if(!fullProfile)return result;
    onProgress('Leyendo datos del jugador…');
    const player=await page('/maimai-mobile/playerData/');
    if(text(player.querySelector('.name_block'))!==userName)throw new Error('La cuenta cambió durante la extracción.');
    const plays=text(player.body).match(/累計プレイ回数[：:]\s*([\d,]+)/);
    if(plays)profile.totalPlayCount=Number(plays[1].replace(/,/g,''));
    result.research.profile=profile;
    for(const [key,path] of [['icons','collection/'],['nameplates','collection/nameplate/'],['frames','collection/frame/'],['partners','collection/partner/']]){
      onProgress(`Leyendo colección: ${key}…`);result.research[key]=collection(await page('/maimai-mobile/'+path));
    }
    result.research.characterLists=[];
    for(const path of ['collection/character/','collection/eventCharacter/']){
      onProgress('Leyendo personajes…');result.research.characterLists.push(characters(await page('/maimai-mobile/'+path)));
    }
    result.research.titles={items:[]};
    for(let rare=0;rare<5;rare++){
      onProgress(`Leyendo títulos · ${rare+1}/5…`);
      const doc=await page('/maimai-mobile/collection/trophy/'+(rare?'?rare='+rare:''));
      result.research.titles.items.push(...titles(doc).items);
    }
    onProgress('Leyendo opciones del juego…');
    const options=await page('/maimai-mobile/home/userOption/updateUserOption/');
    const selects=[...options.querySelectorAll('select[name]')].map(s=>({name:s.name,value:s.value}));
    if(!selects.length)throw new Error('No se encontraron las opciones del juego.');
    result.research.gameOptions={selects};
    onProgress('Leyendo el total DX…');
    const totalPage=await page('/maimai-mobile/ranking/totalDeluxeScore/');
    const totalText=text(totalPage.body).split('あなたの現在のトータルでらっくスコア')[1]?.split('全国ランキング')[0];
    const total=totalText?.match(/([\d,]+)\s*$/)?.[1];
    if(!total)throw new Error('No pude leer el total DX de la cuenta.');
    result.totals={userName,url:origin+'/maimai-mobile/ranking/totalDeluxeScore/',totalDeluxscore:Number(total.replace(/,/g,''))};
    onProgress('Leyendo historial reciente…');
    const recent=await page('/maimai-mobile/record/');
    const urls=[...recent.querySelectorAll('form[action]')].filter(f=>/\/record\/playlogDetail\/$/.test(f.getAttribute('action')||'')).map(f=>detailUrl(f.getAttribute('action'),f.querySelector('input[name="idx"]')?.value));
    if(!urls.length && recent.querySelector('.playlog_top_container'))throw new Error('No pude reconocer los enlaces al historial.');
    for(const [i,url] of [...new Set(urls)].slice(0,50).entries()){
      onProgress(`Leyendo historial · ${i+1}/${Math.min(urls.length,50)}…`);result.history.push(historyDetail(await page(url),url));
    }
    return result;
  }
  function mount(options,send) {
    if(location.origin!==origin||!location.pathname.startsWith('/maimai-mobile/'))return;
    const ready=()=>{
      if(document.getElementById('rythm-net-panel'))return;
      const panel=document.createElement('section');panel.id='rythm-net-panel';
      panel.style.cssText='position:fixed;inset:12px 12px auto auto;z-index:2147483647;background:#151b29;color:#fff;padding:18px;border:2px solid #80e8cc;border-radius:12px;max-width:360px;font:15px/1.5 system-ui;box-shadow:0 6px 30px #0008';
      const label=document.createElement('p');label.textContent='RythmFun · Inicia sesión y pulsa Extraer cuenta.';
      const start=document.createElement('button');start.textContent='Extraer cuenta';
      const cancel=document.createElement('button');cancel.textContent='Cancelar';cancel.hidden=true;
      for(const button of [start,cancel])button.style.cssText='padding:10px;margin:4px;background:#80e8cc;color:#10131c;border:0;border-radius:6px;cursor:pointer';
      panel.append(label,start,cancel);document.body.append(panel);
      start.onclick=async()=>{
        start.disabled=true;cancel.hidden=false;const abort=new AbortController();cancel.onclick=()=>abort.abort();
        try{
          const captured=await capture({fullProfile:options.fullProfile,signal:abort.signal,onProgress:message=>{label.textContent=message;send({kind:'progress',message}).catch(()=>{});}});
          await send({kind:'complete',capture:captured});label.textContent='Listo. Revisa la captura en RythmFun.';cancel.hidden=true;
        }catch(error){label.textContent=error.message;await send({kind:'error',message:error.message}).catch(()=>{});start.disabled=false;cancel.hidden=true;}
      };
    };
    if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',ready,{once:true});else ready();
  }
  globalThis.RythmMaimaiNet={safeUrl,detailUrl,collection,titles,characters,historyDetail,capture,mount};
})();
