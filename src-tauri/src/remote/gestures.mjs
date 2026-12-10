export class Gestures {
  constructor() { this.cancel(); }
  cancel() { this.points = new Map(); this.multi = false; this.blocked = false; this.scroll = 0; this.mx=0; this.my=0; }
  down(id, x, y, time) {
    if (!this.points.size) this.cancel();
    this.points.set(id, {x,y,startX:x,startY:y,time,moved:false});
    if (this.points.size > 1) this.multi = true;
    if (this.points.size > 2) this.blocked = true;
  }
  move(id, x, y) {
    const p = this.points.get(id);
    if (!p) return [];
    const dx = x-p.x, dy = y-p.y;
    p.x=x; p.y=y;
    if (Math.hypot(x-p.startX,y-p.startY)>6) p.moved=true;
    if (this.blocked) return [];
    if (this.multi) {
      if (this.points.size !== 2) return [];
      this.scroll += dy/2;
      const steps = Math.trunc(this.scroll/30);
      this.scroll -= steps*30;
      return steps ? [{type:'scroll',dy:Math.max(-1200,Math.min(1200,steps*120))}] : [];
    }
    this.mx+=dx;this.my+=dy;
    const mx=Math.max(-2000,Math.min(2000,Math.trunc(this.mx)));
    const my=Math.max(-2000,Math.min(2000,Math.trunc(this.my)));
    this.mx-=mx;this.my-=my;
    return mx||my ? [{type:'move',dx:mx,dy:my}] : [];
  }
  up(id, time) {
    const p=this.points.get(id);
    this.points.delete(id);
    return p && !this.multi && !p.moved && time-p.time<350 ? [{type:'click',button:'left'}] : [];
  }
}
