import { Gestures } from './gestures.mjs';
import { InputQueue } from './queue.mjs';

const status=document.querySelector('#status'), reconnect=document.querySelector('#reconnect');
const pad=document.querySelector('#pad'), field=document.querySelector('#text');
const gestures=new Gestures();
// Ordinary stable LAN URL: it can be bookmarked and reopened without pairing.
let socket, queue, timer, heartbeat, retry, ready=false;
const controls=[...document.querySelectorAll('[data-key],[data-button],#send')];
function reset(message) {
  ready=false;gestures.cancel();queue?.close();clearTimeout(timer);clearInterval(heartbeat);
  controls.forEach(x=>x.disabled=true);status.textContent=message;reconnect.hidden=false;
}
function disconnect(message, automatic=false) {
  clearTimeout(retry);retry=undefined;
  const previous=socket;socket=undefined;
  reset(message);previous?.close();
  if(automatic && !document.hidden)retry=setTimeout(connect,1500);
}
function fail(message) { disconnect(message+' Reconectando automáticamente…',true); }
function connect() {
  disconnect('Conectando…');reconnect.hidden=true;
  if(document.hidden)return;
  const ws=socket=new WebSocket(`ws://${location.host}/ws`);
  timer=setTimeout(()=>fail('No hubo respuesta. Comprueba la red y vuelve a conectar.'),5000);
  ws.onmessage=e=>{
    if(socket!==ws)return;
    let result;try{result=JSON.parse(e.data);}catch{fail('Respuesta no válida del gabinete.');return;}
    clearTimeout(timer);
    if(result.error){fail(result.error);return;}
    if(!ready){
      if(result.ready!==true){fail('No se pudo iniciar el control.');return;}
      ready=true;status.textContent='Conectado · listo para controlar';reconnect.hidden=true;
      controls.forEach(x=>x.disabled=false);
      queue=new InputQueue(command=>{
        if(ws.readyState!==WebSocket.OPEN)throw Error('Disconnected');
        ws.send(JSON.stringify(command));
        timer=setTimeout(()=>fail('La conexión dejó de responder. Reconecta para continuar.'),4000);
      },()=>fail('La conexión está atrasada. Reconecta para continuar.'));
      heartbeat=setInterval(()=>{if(ready)queue.push({type:'ping'});},10000);
    }else if(result.ok===true)queue.ack();
  };
  ws.onclose=()=>{if(socket===ws)fail('Desconectado. Esperando al launcher.');};
  ws.onerror=()=>{if(socket===ws)fail('No se pudo conectar. Comprueba que estés en la misma red Wi-Fi y que Windows permita la conexión al launcher.');};
}
function send(command){if(ready)queue.push(command);}
reconnect.onclick=connect;
for(const button of document.querySelectorAll('[data-key]'))button.onclick=()=>send({type:'key',key:button.dataset.key});
for(const button of document.querySelectorAll('[data-button]'))button.onclick=()=>send({type:'click',button:button.dataset.button});
document.querySelector('#typing').onsubmit=e=>{
  e.preventDefault();if(!ready || !field.value)return;
  if(/[\u0000-\u001f\u007f-\u009f]/u.test(field.value)){status.textContent='Envía una línea de texto sin caracteres de control.';return;}
  send({type:'text',text:field.value});field.value='';
};
pad.onpointerdown=e=>{e.preventDefault();if(!ready)return;pad.setPointerCapture(e.pointerId);gestures.down(e.pointerId,e.clientX,e.clientY,performance.now());};
pad.onpointermove=e=>{e.preventDefault();if(ready)gestures.move(e.pointerId,e.clientX,e.clientY).forEach(send);};
pad.onpointerup=e=>{e.preventDefault();if(ready)gestures.up(e.pointerId,performance.now()).forEach(send);};
pad.onpointercancel=()=>gestures.cancel();pad.onlostpointercapture=()=>{ /* pointerup already removed this pointer */ };
pad.oncontextmenu=e=>e.preventDefault();
document.addEventListener('visibilitychange',()=>{
  if(document.hidden)disconnect('Control en pausa. Se reconectará al regresar.');
  else connect();
});
window.addEventListener('pagehide',()=>disconnect('Desconectado.'));
window.addEventListener('pageshow',event=>{if(event.persisted && !document.hidden)connect();});
connect();
