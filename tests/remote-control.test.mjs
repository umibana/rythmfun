import test from 'node:test';
import assert from 'node:assert/strict';
import { Gestures } from '../src-tauri/src/remote/gestures.mjs';
import { InputQueue } from '../src-tauri/src/remote/queue.mjs';

test('tap clicks once, movement and cancellation never click', () => {
  const g = new Gestures();
  g.down(1, 20, 20, 0);
  assert.deepEqual(g.up(1, 100), [{type:'click', button:'left'}]);
  g.down(1, 20, 20, 200);
  assert.deepEqual(g.move(1, 40, 12), [{type:'move', dx:20, dy:-8}]);
  assert.deepEqual(g.up(1, 300), []);
  g.down(1, 20, 20, 400);
  g.cancel();
  assert.deepEqual(g.up(1, 450), []);
});

test('two fingers scroll and lifting one never resumes mouse or taps', () => {
  const g = new Gestures();
  g.down(1, 0, 0, 0); g.down(2, 20, 0, 10);
  assert.deepEqual(g.move(1, 0, -60), [{type:'scroll', dy:-120}]);
  assert.deepEqual(g.up(2, 100), []);
  assert.deepEqual(g.move(1, 100, -100), []);
  assert.deepEqual(g.up(1, 150), []);
});

test('long presses, far excursions returning to start and third finger do not click', () => {
  const g = new Gestures();
  g.down(1, 0, 0, 0); assert.deepEqual(g.up(1, 800), []);
  g.down(1, 0, 0, 900); g.move(1, 15, 0); g.move(1, 0, 0);
  assert.deepEqual(g.up(1, 950), []);
  g.down(1,0,0,1000);g.down(2,10,0,1001);g.down(3,20,0,1002);
  assert.deepEqual(g.move(1,0,100), []);
});

test('slow fractional movement accumulates into precise whole mouse pixels', () => {
  const g=new Gestures();g.down(1,0,0,0);
  const commands=[];
  for(let i=1;i<=100;i++)commands.push(...g.move(1,i/4,-i/4));
  assert.equal(commands.reduce((sum,c)=>sum+c.dx,0),25);
  assert.equal(commands.reduce((sum,c)=>sum+c.dy,0),-25);
});

test('queue preserves click/text order and coalesces pending movement', () => {
  const sent=[]; const q = new InputQueue(x=>sent.push(x));
  q.push({type:'click',button:'left'});
  q.push({type:'move',dx:2,dy:3});q.push({type:'move',dx:4,dy:-1});
  q.push({type:'text',text:'hola'});
  assert.deepEqual(sent,[{type:'click',button:'left'}]);
  q.ack(); q.ack();
  assert.deepEqual(sent,[{type:'click',button:'left'},{type:'move',dx:6,dy:2},{type:'text',text:'hola'}]);
});

test('disconnect discards pending input, including after reconnect', () => {
  const sent=[];const q=new InputQueue(x=>sent.push(x));
  q.push({type:'key',key:'Enter'});q.push({type:'text',text:'stale'});
  q.close();q.ack();q.push({type:'click',button:'left'});
  assert.deepEqual(sent,[{type:'key',key:'Enter'}]);
});

test('backlogged input closes the queue instead of replaying stale clicks', () => {
  let failed=false;const q=new InputQueue(()=>{},()=>{failed=true;});
  for(let i=0;i<70;i++)q.push({type:'key',key:'Enter'});
  assert.equal(failed,true);
});
