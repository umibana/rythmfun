export class InputQueue {
  constructor(send, fail=()=>{}) { this.send=send; this.fail=fail; this.pending=[]; this.waiting=false; this.closed=false; }
  push(command) {
    if (this.closed) return;
    const tail=this.pending.at(-1);
    if(command.type==='move' && tail?.type==='move' && Math.abs(tail.dx+command.dx)<=2000 && Math.abs(tail.dy+command.dy)<=2000) {
      tail.dx+=command.dx;tail.dy+=command.dy;
    } else this.pending.push({...command});
    if(this.pending.length>64) { this.close();this.fail();return; }
    this.flush();
  }
  flush() {
    if(this.closed || this.waiting || !this.pending.length) return;
    this.waiting=true;
    try { this.send(this.pending.shift()); } catch { this.close();this.fail(); }
  }
  ack() { if(!this.closed) { this.waiting=false;this.flush(); } }
  close() { this.closed=true;this.pending=[];this.waiting=false; }
}
