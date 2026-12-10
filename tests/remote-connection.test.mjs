import test from 'node:test';
import assert from 'node:assert/strict';

let run=0;
async function phoneScenario(check) {
  const originals=new Map(['document','location','history','window','WebSocket','setTimeout','clearTimeout','setInterval','clearInterval'].map(k=>[k,globalThis[k]]));
  const controls=[{disabled:true,dataset:{key:'Enter'}},{disabled:true,dataset:{button:'left'}},{disabled:true}];
  const elements=new Map(['status','reconnect','pad','text','typing'].map(id=>['#'+id,{textContent:'',hidden:false,value:'',setPointerCapture(){}}]));
  const events=new Map(), timers=new Map(), sockets=[];let timerId=0;
  const doc={hidden:false,querySelector:s=>elements.get(s),querySelectorAll:s=>s==='[data-key]'?[controls[0]]:s==='[data-button]'?[controls[1]]:controls,addEventListener:(name,fn)=>events.set(name,fn)};
  class Socket {
    static OPEN=1;
    constructor(url){this.url=url;this.readyState=1;this.sent=[];sockets.push(this);}
    send(value){this.sent.push(JSON.parse(value));}
    close(){this.readyState=3;this.onclose?.();}
  }
  Object.assign(globalThis,{document:doc,location:{host:'192.168.1.20:7421',pathname:'/',hash:''},history:{replaceState(){}},window:{addEventListener:(name,fn)=>events.set(name,fn)},WebSocket:Socket,
    setTimeout:(fn,ms)=>{timers.set(++timerId,{fn,ms});return timerId;},clearTimeout:id=>timers.delete(id),setInterval:()=>++timerId,clearInterval(){}});
  try {
    await import(`../src-tauri/src/remote/control.mjs?connection-test=${++run}`);
    await check({sockets,controls,elements,doc,events,timers,ready:ws=>ws.onmessage({data:'{"ready":true}'})});
  } finally {for(const [key,value]of originals){if(value===undefined)delete globalThis[key];else globalThis[key]=value;}}
}

test('a bookmarked LAN URL opens the touchpad without a code',()=>phoneScenario(({sockets,controls,elements,ready})=>{
  assert.equal(sockets.length,1,'the saved ordinary URL should open a connection');
  assert.equal(sockets[0].url,'ws://192.168.1.20:7421/ws');
  ready(sockets[0]);assert.equal(controls[0].disabled,false);
  assert.match(elements.get('#status').textContent,/Conectado/);
  assert.deepEqual(sockets[0].sent,[],'there is no pairing handshake');
}));

test('returning to the phone page reconnects automatically and drops stale inputs',()=>phoneScenario(({sockets,controls,elements,doc,events,ready})=>{
  assert.equal(sockets.length,1);ready(sockets[0]);
  elements.get('#text').value='old text';elements.get('#typing').onsubmit({preventDefault(){}});
  controls[0].onclick(); // queued behind the text acknowledgement
  doc.hidden=true;events.get('visibilitychange')();assert.equal(controls[0].disabled,true);
  doc.hidden=false;events.get('visibilitychange')();
  assert.equal(sockets.length,2);ready(sockets[1]);
  assert.deepEqual(sockets[1].sent,[],'old text and Enter must never replay');
}));

test('network loss retries without needing the desktop and does not replay pending clicks',()=>phoneScenario(({sockets,controls,timers,ready})=>{
  assert.equal(sockets.length,1);ready(sockets[0]);
  controls[1].onclick();controls[0].onclick();
  sockets[0].onclose();
  const retry=[...timers.values()].find(t=>t.ms===1500);
  assert.ok(retry,'lost connections must schedule automatic reconnect');retry.fn();
  assert.equal(sockets.length,2);ready(sockets[1]);assert.deepEqual(sockets[1].sent,[]);
  controls[0].onclick();assert.deepEqual(sockets[1].sent,[{type:'key',key:'Enter'}]);
}));
