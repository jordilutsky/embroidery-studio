
/* =====================================================================
   view
   ===================================================================== */
const cv=$('#cv'),ctx=cv.getContext('2d'),rx=$('#rulerX'),ry=$('#rulerY'),vp=$('#vp');let dpr=1;
const W2S=(x,y)=>[x*view.z+view.ox,y*view.z+view.oy], S2W=(x,y)=>[(x-view.ox)/view.z,(y-view.oy)/view.z];
function home(){const b=unionB(shapes(true).map(s=>geo(s.d).b))||hoopRect();view.z=Z100;view.ox=vp.clientWidth/2-(b.x+b.w/2)*view.z;view.oy=vp.clientHeight/2-(b.y+b.h/2)*view.z;draw()}
function zoomAt(f,sx,sy){const nz=Math.max(0.3,Math.min(400,view.z*f));const[wx,wy]=S2W(sx,sy);view.z=nz;view.ox=sx-wx*nz;view.oy=sy-wy*nz;draw()}
let raf=0;function draw(){if(!raf)raf=requestAnimationFrame(()=>{raf=0;render()})}
function css(v){return getComputedStyle(document.documentElement).getPropertyValue(v).trim()}
function sizeCanvas(c,w,h){if(c.width!==Math.round(w*dpr)||c.height!==Math.round(h*dpr)){c.width=Math.round(w*dpr);c.height=Math.round(h*dpr)}}
function worldT(m){ctx.setTransform(dpr*view.z,0,0,dpr*view.z,dpr*view.ox,dpr*view.oy);if(m)ctx.transform(m.a,m.b,m.c,m.d,m.tx,m.ty)}
function screenT(){ctx.setTransform(dpr,0,0,dpr,0,0)}
function render(){if(!doc)return;dpr=window.devicePixelRatio||1;const W=vp.clientWidth,H=vp.clientHeight;sizeCanvas(cv,W,H);screenT();ctx.clearRect(0,0,W,H);
  const C={grid1:css('--grid1'),grid2:css('--grid2'),line:css('--line'),muted:css('--muted'),accent:css('--accent'),fg:css('--fg'),panel:css('--panel'),warn:css('--warn')};
  drawGrid(W,H,C);drawHoop(C);
  const moving=tmp&&tmp.m?new Set(wholeShapes().map(s=>s.id)):null;
  drawArt(C,moving);
  if(vmode==='thread'||vmode==='stitch')drawStitches(C);
  if(moving){shapes(false).filter(s=>moving.has(s.id)).forEach(sh=>{worldT(tmp.m);cellsOf(sh).forEach(c=>{const f=eff(sh,c);const g=geo(c.d);if(sh.line){ctx.strokeStyle=f.color;ctx.lineWidth=1/view.z;ctx.stroke(g.p2d)}else{ctx.globalAlpha=.55;ctx.fillStyle=f.color;ctx.fill(g.p2d,'evenodd');ctx.globalAlpha=1}})})}
  drawOverlay(C);drawRulers(C);$('#zVal').textContent=Math.round(view.z/Z100*100)+'%';placeChip()}
function drawGrid(W,H,C){const U=UNITS[doc.units];const[x0,y0]=S2W(0,0),[x1,y1]=S2W(W,H);const H0=hoopRect();
  const lines=(step,col)=>{const s=step*U.mm;if(s*view.z<7)return;ctx.strokeStyle=col;ctx.lineWidth=1;ctx.beginPath();for(let x=Math.ceil((x0-H0.x)/s)*s+H0.x;x<=x1;x+=s){const X=Math.round(x*view.z+view.ox)+.5;ctx.moveTo(X,0);ctx.lineTo(X,H)}for(let y=Math.ceil((y0-H0.y)/s)*s+H0.y;y<=y1;y+=s){const Y=Math.round(y*view.z+view.oy)+.5;ctx.moveTo(0,Y);ctx.lineTo(W,Y)}ctx.stroke()};
  lines(U.minor,C.grid1);lines(U.major,C.grid2)}
function drawHoop(C){const h=hoopRect();const[a,b]=W2S(h.x,h.y);const w=h.w*view.z,hh=h.h*view.z,r=Math.min(14*view.z,w/4);ctx.save();ctx.strokeStyle=C.muted;ctx.globalAlpha=.55;ctx.lineWidth=1.5;ctx.setLineDash([6,5]);ctx.beginPath();ctx.roundRect(a,b,w,hh,r);ctx.stroke();ctx.setLineDash([]);const[cx,cy]=W2S(0,0);ctx.beginPath();ctx.moveTo(cx-8,cy);ctx.lineTo(cx+8,cy);ctx.moveTo(cx,cy-8);ctx.lineTo(cx,cy+8);ctx.stroke();ctx.globalAlpha=1;ctx.fillStyle=C.muted;ctx.font='500 11px Inter,system-ui,sans-serif';ctx.fillText(h.n+' hoop',a+2,b-7);
  const db=getPlan().bounds;if(db&&(db.w>h.w+0.01||db.h>h.h+0.01)){const nx=Math.ceil(db.w/h.w),ny=Math.ceil(db.h/h.h);ctx.strokeStyle=C.warn;ctx.setLineDash([3,4]);ctx.globalAlpha=.7;for(let i=0;i<nx;i++)for(let j=0;j<ny;j++){const[x,y]=W2S(db.x+i*h.w,db.y+j*h.h);ctx.strokeRect(x,y,h.w*view.z,h.h*view.z)}ctx.setLineDash([])}ctx.restore()}
function drawArt(C,moving){const ss=shapes(false);const vec=vmode==='vector',out=vmode==='outline';
  ss.forEach(sh=>{if(moving&&moving.has(sh.id))return;worldT();const cs=cellsOf(sh);cs.forEach(c=>{const f=eff(sh,c);const g=geo(c.d);
    if(sh.line){ctx.strokeStyle=f.color;ctx.lineWidth=Math.max(0.35,1.2/view.z);if(vec||out)ctx.stroke(g.p2d);return}
    if(vec){ctx.fillStyle=f.color;ctx.fill(g.p2d,'evenodd');if(cs.length>1||lum(f.color)>0.92){ctx.strokeStyle=lum(f.color)>0.92?'rgba(0,0,0,.22)':shade(f.color,0.6);ctx.lineWidth=0.8/view.z;ctx.stroke(g.p2d)}}
    else if(out){ctx.strokeStyle=lum(f.color)>0.85?C.fg:f.color;ctx.lineWidth=1.1/view.z;ctx.stroke(g.p2d)}
    else{ctx.globalAlpha=f.stitch==='none'?0.22:0.08;ctx.fillStyle=f.color;ctx.fill(g.p2d,'evenodd');if(f.stitch==='none'){ctx.globalAlpha=0.7;ctx.setLineDash([4/view.z,3/view.z]);ctx.strokeStyle=C.muted;ctx.lineWidth=0.8/view.z;ctx.stroke(g.p2d);ctx.setLineDash([])}ctx.globalAlpha=1}});
    // walls and slices belong to the shape: always drawn in vector and outline views
    const showW=vec||out||['wall','slice','direct'].includes(tool)||wholeShapes().includes(sh)||selShapes().includes(sh);
    if(showW){screenT();sh.walls.forEach(w=>{const[a,b]=W2S(...w.a),[c,d]=W2S(...w.b);ctx.strokeStyle=vec?'rgba(0,0,0,.55)':C.fg;ctx.globalAlpha=vec?1:.75;ctx.lineWidth=1.3;ctx.beginPath();ctx.moveTo(a,b);ctx.lineTo(c,d);ctx.stroke();ctx.globalAlpha=1;if(['wall','slice'].includes(tool))[[a,b],[c,d]].forEach(([x,y])=>{ctx.fillStyle=C.panel;ctx.strokeStyle=C.fg;ctx.lineWidth=1.2;ctx.beginPath();ctx.arc(x,y,3.2,0,7);ctx.fill();ctx.stroke()})});
      sh.seams.forEach(w=>{const[a,b]=W2S(...w.a),[c,d]=W2S(...w.b);ctx.strokeStyle=C.muted;ctx.lineWidth=1.2;ctx.setLineDash([5,4]);ctx.beginPath();ctx.moveTo(a,b);ctx.lineTo(c,d);ctx.stroke();ctx.setLineDash([])})}})}
function drawStitches(C){const P=getPlan();if(!P.total)return;const lim=playIdx<0?P.total:playIdx;const thread=vmode==='thread';const st=stale();
  const wB=Math.max(0.42,1.6/view.z),wT=Math.max(0.3,1/view.z);worldT();ctx.lineCap='round';ctx.lineJoin='round';if(st)ctx.globalAlpha=0.4;
  for(const r of P.runs){if(r.start>=lim)break;const n=Math.min(r.n,lim-r.start);if(n<2)continue;const path=new Path2D();path.moveTo(r.pts[0],r.pts[1]);for(let i=1;i<n;i++)path.lineTo(r.pts[i*2],r.pts[i*2+1]);
    const col=r.color;if(thread){ctx.strokeStyle=shade(col,0.62);ctx.lineWidth=wB;ctx.stroke(path);ctx.strokeStyle=col;ctx.lineWidth=wT;ctx.stroke(path);ctx.strokeStyle='rgba(255,255,255,.28)';ctx.lineWidth=wT*0.35;ctx.stroke(path)}
    else{ctx.strokeStyle=lum(col)>0.85?'#9aa3a0':col;ctx.lineWidth=1/view.z;ctx.stroke(path);if(view.z>9){ctx.fillStyle=C.fg;for(let i=0;i<n;i++)ctx.fillRect(r.pts[i*2]-0.6/view.z,r.pts[i*2+1]-0.6/view.z,1.2/view.z,1.2/view.z)}}}
  if(!thread){ctx.strokeStyle='rgba(214,18,126,.5)';ctx.lineWidth=0.8/view.z;ctx.setLineDash([3/view.z,3/view.z]);ctx.beginPath();for(let k=1;k<P.runs.length;k++){const a=P.runs[k-1],b=P.runs[k];if(b.start>=lim)break;if(!b.trim&&a.bi===b.bi)continue;ctx.moveTo(a.pts[a.n*2-2],a.pts[a.n*2-1]);ctx.lineTo(b.pts[0],b.pts[1])}ctx.stroke();ctx.setLineDash([])}
  ctx.globalAlpha=1;
  if(playIdx>=0&&lim>0){let r=P.runs.find(r=>lim-1>=r.start&&lim-1<r.start+r.n);if(r){const i=lim-1-r.start;const[x,y]=W2S(r.pts[i*2],r.pts[i*2+1]);screenT();ctx.strokeStyle=C.fg;ctx.lineWidth=1.5;ctx.beginPath();ctx.arc(x,y,6,0,7);ctx.moveTo(x-10,y);ctx.lineTo(x+10,y);ctx.moveTo(x,y-10);ctx.lineTo(x,y+10);ctx.stroke()}}}
function strokeD(d,col,w,fillA,m){const g=geo(d);worldT(m);if(fillA){ctx.globalAlpha=fillA;ctx.fillStyle=col;ctx.fill(g.p2d,'evenodd');ctx.globalAlpha=1}ctx.strokeStyle=col;ctx.lineWidth=w/view.z;ctx.stroke(g.p2d)}
function drawOverlay(C){
  // what you're pointing at is pink
  if(!tmp&&hover&&!hoverWall){if(hover.pocket)strokeD(hover.pocket.d,PINK,1.6,0.25);else if(hover.cell)strokeD(hover.cell.d,PINK,1.6,0.16);else if(hover.shapes)hover.shapes.forEach(sh=>cellsOf(sh).forEach(c=>strokeD(c.d,PINK,1.6,0.14)))}
  // selection
  const dragM=tmp&&tmp.m?tmp.m:null;const cs=selCells();
  cs.forEach(o=>strokeD(o.cell.d,C.accent,1.4,0,o.whole?dragM:null));
  const b=selB();if(b&&tool==='select'&&wholeShapes().length){screenT();let[x,y]=W2S(b.x,b.y),w=b.w*view.z,h=b.h*view.z;
    if(dragM){const p0=dragM.transform(new paper.Point(b.x,b.y)),p1=dragM.transform(new paper.Point(b.x+b.w,b.y+b.h));[x,y]=W2S(Math.min(p0.x,p1.x),Math.min(p0.y,p1.y));w=Math.abs(p1.x-p0.x)*view.z;h=Math.abs(p1.y-p0.y)*view.z}
    ctx.strokeStyle=C.accent;ctx.lineWidth=1;ctx.setLineDash([3,3]);ctx.strokeRect(x-4,y-4,w+8,h+8);ctx.setLineDash([]);[[x-4,y-4],[x+w+4,y-4],[x-4,y+h+4],[x+w+4,y+h+4]].forEach(([a,c])=>{ctx.fillStyle=C.panel;ctx.fillRect(a-4.5,c-4.5,9,9);ctx.strokeRect(a-4.5,c-4.5,9,9)})}
  // walls: pink on hover, teal when picked
  screenT();const hw=hoverWall||null,sw=selWall();[hw,sw].forEach((id,i)=>{if(!id)return;const w=node(id);if(!w)return;const[a,b2]=W2S(...w.a),[c,d]=W2S(...w.b);ctx.strokeStyle=i===0&&id!==sw?PINK:C.accent;ctx.lineWidth=4;ctx.lineCap='round';ctx.beginPath();ctx.moveTo(a,b2);ctx.lineTo(c,d);ctx.stroke();ctx.lineCap='butt'});
  // satin helper: ZigZag's own verdict, circled where satin can't work
  if(ENG.satin)Object.entries(ENG.satin).forEach(([k,info])=>info.problems.forEach(p=>{const rb=ringsBounds(p.rings);const[x,y]=W2S(rb.x+rb.w/2,rb.y+rb.h/2);const r=Math.max(10,Math.hypot(rb.w,rb.h)/2*view.z+4);screenT();ctx.strokeStyle=RED;ctx.lineWidth=2;ctx.setLineDash([5,4]);ctx.beginPath();ctx.arc(x,y,r,0,7);ctx.stroke();ctx.setLineDash([]);ctx.fillStyle=RED;ctx.beginPath();ctx.arc(x+r*0.71,y-r*0.71,7,0,7);ctx.fill();ctx.fillStyle='#fff';ctx.font='700 10px Inter,system-ui,sans-serif';ctx.textAlign='center';ctx.fillText('!',x+r*0.71,y-r*0.71+3.5);ctx.textAlign='left'}));
  // Auto-split: where ZigZag would cut the selected satin into columns
  cs.filter(o=>eff(o.sh,o.cell).stitch==='satin').slice(0,30).forEach(o=>autoSplitLines(o.sh,o.cell).forEach(l=>{screenT();const[a,b2]=W2S(...l.a),[c,d]=W2S(...l.b);ctx.strokeStyle=PINK;ctx.lineWidth=2;ctx.setLineDash([4,3]);ctx.beginPath();ctx.moveTo(a,b2);ctx.lineTo(c,d);ctx.stroke();ctx.setLineDash([])}));
  // Angle handles
  if(tool==='angle'){const z=ztCell();if(z){screenT();
    if(z.f.stitch==='fill'&&z.f.guide){const g=z.f.guide.map(p=>W2S(...p));const ign=guideIgnored(z.sh,z.cell);ctx.strokeStyle=ign?C.warn:BLUE;ctx.lineWidth=2;ctx.beginPath();g.forEach((p,i)=>i?ctx.lineTo(...p):ctx.moveTo(...p));ctx.stroke();
      const e=g[g.length-1],e2=g[g.length-2];const an=Math.atan2(e[1]-e2[1],e[0]-e2[0]);ctx.fillStyle=ign?C.warn:BLUE;ctx.beginPath();ctx.moveTo(e[0]+Math.cos(an)*12,e[1]+Math.sin(an)*12);ctx.lineTo(e[0]+Math.cos(an+2.6)*9,e[1]+Math.sin(an+2.6)*9);ctx.lineTo(e[0]+Math.cos(an-2.6)*9,e[1]+Math.sin(an-2.6)*9);ctx.fill();
      g.forEach((p,i)=>{const on=tmp&&tmp.kind==='guide'&&tmp.i===i;ctx.fillStyle=on?PINK:C.panel;ctx.strokeStyle=ign?C.warn:BLUE;ctx.lineWidth=1.6;ctx.fillRect(p[0]-5,p[1]-5,10,10);ctx.strokeRect(p[0]-5,p[1]-5,10,10)})}
    if(z.f.stitch==='satin'&&z.f.cols){z.f.cols.forEach(c=>{[c.a,c.b].forEach(r=>{ctx.strokeStyle=BLUE;ctx.globalAlpha=.35;ctx.lineWidth=1;ctx.beginPath();r.forEach((p,i)=>{const q=W2S(...p);i?ctx.lineTo(...q):ctx.moveTo(...q)});ctx.stroke();ctx.globalAlpha=1});
      c.rungs.forEach(r=>{const[a,b2]=W2S(r[0],r[1]),[cc,d]=W2S(r[2],r[3]);ctx.strokeStyle=BLUE;ctx.lineWidth=2;ctx.beginPath();ctx.moveTo(a,b2);ctx.lineTo(cc,d);ctx.stroke();[[a,b2],[cc,d]].forEach(([x,y])=>{ctx.fillStyle=C.panel;ctx.beginPath();ctx.arc(x,y,5,0,7);ctx.fill();ctx.stroke()})})})}}}
  // drawing in progress
  screenT();
  if(tmp&&tmp.kind==='wall'){const[a,b2]=W2S(...tmp.a);ctx.strokeStyle=tmp.slice?RED:C.fg;ctx.lineWidth=2;if(tmp.cur){const[c,d]=W2S(...tmp.cur.p);ctx.setLineDash(tmp.slice?[6,4]:[]);ctx.beginPath();ctx.moveTo(a,b2);ctx.lineTo(c,d);ctx.stroke();ctx.setLineDash([])}ctx.fillStyle=PINK;ctx.beginPath();ctx.arc(a,b2,5,0,7);ctx.fill()}
  const snap=tmp&&tmp.kind==='wall'?tmp.cur:(hover&&hover.snap);if(snap&&snap.kind!=='free'){const[x,y]=W2S(...snap.p);ctx.strokeStyle=PINK;ctx.lineWidth=2;ctx.beginPath();ctx.arc(x,y,snap.kind==='end'?7:5,0,7);ctx.stroke()}
  if(tmp&&tmp.kind==='pen'){const pts=tmp.pts.map(p=>W2S(p[0],p[1]));const cur=tmp.cur?W2S(tmp.cur[0],tmp.cur[1]):null;ctx.strokeStyle=C.accent;ctx.lineWidth=2;ctx.beginPath();pts.forEach((p,i)=>i?ctx.lineTo(p[0],p[1]):ctx.moveTo(p[0],p[1]));if(cur)ctx.lineTo(cur[0],cur[1]);ctx.stroke();pts.forEach((p,i)=>{ctx.fillStyle=i===0&&tmp.nearStart?PINK:C.panel;ctx.beginPath();ctx.arc(p[0],p[1],i===0?6:4,0,7);ctx.fill();ctx.stroke()})}
  if(tmp&&tmp.kind==='marquee'){const[x0,y0]=W2S(tmp.a[0],tmp.a[1]),[x1,y1]=W2S(tmp.b[0],tmp.b[1]);ctx.fillStyle=C.accent;ctx.globalAlpha=.08;ctx.fillRect(Math.min(x0,x1),Math.min(y0,y1),Math.abs(x1-x0),Math.abs(y1-y0));ctx.globalAlpha=1;ctx.strokeStyle=C.accent;ctx.setLineDash([5,4]);ctx.strokeRect(Math.min(x0,x1),Math.min(y0,y1),Math.abs(x1-x0),Math.abs(y1-y0));ctx.setLineDash([])}
  if(tmp&&(tmp.kind==='rect'||tmp.kind==='ellipse')&&tmp.b){const[x0,y0]=W2S(tmp.a[0],tmp.a[1]),[x1,y1]=W2S(tmp.b[0],tmp.b[1]);ctx.strokeStyle=C.accent;ctx.lineWidth=1.5;ctx.beginPath();if(tmp.kind==='rect')ctx.rect(Math.min(x0,x1),Math.min(y0,y1),Math.abs(x1-x0),Math.abs(y1-y0));else ctx.ellipse((x0+x1)/2,(y0+y1)/2,Math.abs(x1-x0)/2,Math.abs(y1-y0)/2,0,0,7);ctx.stroke()}}
function drawRulers(C){const W=rx.clientWidth,H=ry.clientHeight;sizeCanvas(rx,W,24);sizeCanvas(ry,24,H);const U=UNITS[doc.units];const H0=hoopRect();
  const step=[U.minor,U.major,U.major*2,U.major*5,U.major*10].find(s=>s*U.mm*view.z>=48)||U.major*20;const sub=step/(doc.units==='in'?4:5);
  [[rx,'x'],[ry,'y']].forEach(([c,ax])=>{const g=c.getContext('2d');g.setTransform(dpr,0,0,dpr,0,0);g.clearRect(0,0,c.width,c.height);g.fillStyle=C.muted;g.strokeStyle=C.muted;g.font='10px Inter,system-ui,sans-serif';g.lineWidth=1;const len=ax==='x'?W:H;const o=ax==='x'?view.ox:view.oy;const org=ax==='x'?H0.x:H0.y;const s0=((0-o)/view.z-org)/U.mm,s1=((len-o)/view.z-org)/U.mm;g.beginPath();
    for(let v=Math.floor(s0/sub)*sub;v<=s1;v+=sub){const p=Math.round((v*U.mm+org)*view.z+o)+.5;const major=Math.abs(v/step-Math.round(v/step))<1e-6;const t=major?12:5;if(ax==='x'){g.moveTo(p,24);g.lineTo(p,24-t)}else{g.moveTo(24,p);g.lineTo(24-t,p)}
      if(major){const lbl=(+v.toFixed(2)).toString();if(ax==='x')g.fillText(lbl,p+3,10);else{g.save();g.translate(10,p+3);g.rotate(-Math.PI/2);g.fillText(lbl,0,0);g.restore()}}}g.stroke()});
  $('#cornerU').textContent=doc.units}
function placeChip(){const id=selWall();const ch=$('#wallChip');if(!id||tmp){ch.hidden=true;return}const w=node(id);const[x,y]=W2S((w.a[0]+w.b[0])/2,(w.a[1]+w.b[1])/2);ch.style.left=(x+24)+'px';ch.style.top=(y+24)+'px';const isSeam=kindOf(id)==='seam';$$('#wallChip [data-wk]').forEach(b=>b.classList.toggle('on',(b.dataset.wk==='slice')===isSeam));ch.hidden=false}

/* =====================================================================
   pointer
   ===================================================================== */
let down=null,lastClick={t:0,x:0,y:0};
function ev(e){const r=vp.getBoundingClientRect();const sx=e.clientX-r.left,sy=e.clientY-r.top;const[x,y]=S2W(sx,sy);return{sx,sy,x,y}}
function handleAt(sx,sy){const b=selB();if(!b||tool!=='select'||!wholeShapes().length)return null;const[x,y]=W2S(b.x,b.y),w=b.w*view.z,h=b.h*view.z;const hs=[[x-4,y-4,'tl'],[x+w+4,y-4,'tr'],[x-4,y+h+4,'bl'],[x+w+4,y+h+4,'br']];return hs.find(([a,c])=>Math.abs(a-sx)<8&&Math.abs(c-sy)<8)?.[2]||null}
function selectCell(sh,cell,add){const e=ensureEntry(sh,cell);sel=add?(sel.includes(e.id)?sel.filter(x=>x!==e.id):[...sel,e.id]):[e.id]}
vp.addEventListener('pointerdown',e=>{if(!doc)return;vp.setPointerCapture(e.pointerId);const p=ev(e);closePops();
  const dbl=Date.now()-lastClick.t<350&&Math.hypot(p.sx-lastClick.x,p.sy-lastClick.y)<6;lastClick={t:Date.now(),x:p.sx,y:p.sy};
  if(tool==='hand'||spaceDown||e.button===1){down={kind:'pan',sx:p.sx,sy:p.sy,ox:view.ox,oy:view.oy};vp.classList.add('panning');return}
  if(tool==='select'||tool==='direct'){
    const hd=handleAt(p.sx,p.sy);if(hd){const b=selB();const anc={tl:[b.x+b.w,b.y+b.h],tr:[b.x,b.y+b.h],bl:[b.x+b.w,b.y],br:[b.x,b.y]}[hd];down={kind:'scale',anc,b,start:[p.x,p.y]};tmp={kind:'scale',m:null};return}
    const w=wallAt(p.x,p.y);if(w){sel=[w];panels();draw();return}
    const h=hitCell(p.x,p.y);
    if(h){if(tool==='direct'||e.metaKey||e.ctrlKey||dbl){selectCell(h.sh,h.cell,e.shiftKey);panels();draw();return}
      const id=topAncestor(h.sh.id).id;if(e.shiftKey)sel=sel.includes(id)?sel.filter(x=>x!==id):[...sel,id];else if(!wholeShapes().includes(h.sh))sel=[id];
      panels();down={kind:'move',start:[p.x,p.y],moved:false};tmp={kind:'move',m:null};draw();return}
    if(!e.shiftKey)sel=[];zt=null;down={kind:'marquee'};tmp={kind:'marquee',a:[p.x,p.y],b:[p.x,p.y]};panels();draw();return}
  if(tool==='fill'){const pk=pocketAt(p.x,p.y);if(pk)fillPocket(pk);else toast('Click inside a shape to fill it with thread');return}
  if(tool==='pen'){if(!tmp||tmp.kind!=='pen')tmp={kind:'pen',pts:[],segs:[]};if(tmp.nearStart&&tmp.pts.length>2){finishPen(true);return}if(dbl&&tmp.pts.length>1){finishPen(false);return}tmp.pts.push([p.x,p.y]);tmp.segs.push({p:[p.x,p.y],h:null});down={kind:'penhandle',i:tmp.segs.length-1,start:[p.x,p.y]};draw();return}
  if(tool==='rect'||tool==='ellipse'){tmp={kind:tool,a:[p.x,p.y],b:null};down={kind:'shape'};return}
  if(tool==='wall'||tool==='slice'){const slice=tool==='slice';
    if(!tmp||tmp.kind!=='wall'){const s=snapPt(p.x,p.y);
      if(s.kind==='wall'){const id=wallAt(p.x,p.y);if(id){sel=[id];panels();draw();return}}
      if(!s.sh){const h=hitCell(p.x,p.y);if(!h||h.sh.line){toast('Start the wall on a shape: its edge, inside it, or the end of another wall');return}s.sh=h.sh}
      sel=sel.filter(id=>kindOf(id)!=='wall'&&kindOf(id)!=='seam');tmp={kind:'wall',slice,a:s.p,sh:s.sh,cur:null};hint();draw();return}
    const s=snapPt(p.x,p.y,tmp.sh);const a=tmp.a,b=s.p,sh=tmp.sh;if(Math.hypot((b[0]-a[0])*view.z,(b[1]-a[1])*view.z)<4)return;tmp=null;
    if(slice)doSlice(sh,a,b);else addWall(a,b,sh);hint();return}
  if(tool==='angle'){const z=ztCell();
    if(z&&z.f.stitch==='fill'&&z.f.guide){const g=z.f.guide;for(let i=0;i<g.length;i++){const[x,y]=W2S(...g[i]);if(Math.abs(x-p.sx)<8&&Math.abs(y-p.sy)<8){if(e.altKey||dbl){if(g.length>2)change(()=>{const ee=node(z.f.e.id);ee.guide.splice(i,1)});return}down={kind:'guide',i,snap:snapshot()};tmp={kind:'guide',i};return}}
      for(let i=1;i<g.length;i++){const a=W2S(...g[i-1]),b=W2S(...g[i]);if(segDist(a,b,[p.sx,p.sy])<6){change(()=>{node(z.f.e.id).guide.splice(i,0,[p.x,p.y])});down={kind:'guide',i,snap:snapshot(),from:[p.x,p.y]};tmp={kind:'guide',i};return}}}
    if(z&&z.f.stitch==='satin'&&z.f.cols){const cols=z.f.cols;for(let ci=0;ci<cols.length;ci++){const c=cols[ci];for(let ri=0;ri<c.rungs.length;ri++){const r=c.rungs[ri];for(const end of[0,1]){const[x,y]=W2S(r[end*2],r[end*2+1]);if(Math.hypot(x-p.sx,y-p.sy)<9){if(e.altKey||dbl){if(c.rungs.length>2)change(()=>{node(z.f.e.id).cols[ci].rungs.splice(ri,1)});return}down={kind:'rung',ci,ri,end,snap:snapshot()};tmp={kind:'rung'};return}}}}
      // a click between the rails adds a handle there
      for(let ci=0;ci<cols.length;ci++){const c=cols[ci];const rs=c.closed?[c.a,c.b]:[[...c.a,...c.b.slice().reverse()]];if(pointIn(rs,p.x,p.y)){const pa=railPoint(c.a,[p.x,p.y]),pb=railPoint(c.b,[p.x,p.y]);const s=nearestOnPl(c.a,pa).s;change(()=>{const cc=node(z.f.e.id).cols[ci];const i=cc.rungs.findIndex(r=>nearestOnPl(cc.a,[r[0],r[1]]).s>s);cc.rungs.splice(i<0?cc.rungs.length:i,0,[pa[0],pa[1],pb[0],pb[1]])});toast('Handle added');return}}}
    const h=hitCell(p.x,p.y);if(h){angleTarget(h.sh,h.cell);return}zt=null;sel=[];panels();draw();return}
});
vp.addEventListener('pointermove',e=>{if(!doc)return;const p=ev(e);
  if(!down){let h=null,hw=null;
    if(['select','direct','wall','slice'].includes(tool)&&!(tmp&&tmp.kind==='wall'))hw=wallAt(p.x,p.y);
    if(!hw){if(tool==='fill'){const pk=pocketAt(p.x,p.y);if(pk)h={pocket:pk}}
      else if(tool==='select'){const c=hitCell(p.x,p.y);if(c)h=(e.metaKey||e.ctrlKey)?{cell:c.cell}:{shapes:shapesIn(topAncestor(c.sh.id))}}
      else if(tool==='direct'||tool==='angle'){const c=hitCell(p.x,p.y);if(c)h={cell:c.cell}}
      else if(tool==='wall'||tool==='slice'){if(tmp&&tmp.kind==='wall')tmp.cur=snapPt(p.x,p.y,tmp.sh);else h={snap:snapPt(p.x,p.y)}}}
    hover=h;hoverWall=hw;
    vp.style.cursor=hw?'pointer':(handleAt(p.sx,p.sy)?'nwse-resize':'');draw();return}
  if(down.kind==='pan'){view.ox=down.ox+p.sx-down.sx;view.oy=down.oy+p.sy-down.sy;draw();return}
  if(down.kind==='move'){const dx=p.x-down.start[0],dy=p.y-down.start[1];if(Math.hypot(dx*view.z,dy*view.z)>3)down.moved=true;if(down.moved){tmp.m=new paper.Matrix().translate(dx,dy);draw()}return}
  if(down.kind==='scale'){const a=down.anc;let sx=(p.x-a[0])/((down.start[0]-a[0])||1),sy=(p.y-a[1])/((down.start[1]-a[1])||1);if(lockAR!==e.shiftKey){const s=Math.abs(sx)>Math.abs(sy)?sx:sy;sx=sy=s}tmp.m=new paper.Matrix().translate(a[0],a[1]).scale(sx,sy).translate(-a[0],-a[1]);draw();return}
  if(down.kind==='marquee'){tmp.b=[p.x,p.y];draw();return}
  if(down.kind==='penhandle'){const sgm=tmp.segs[down.i];const dx=p.x-down.start[0],dy=p.y-down.start[1];if(Math.hypot(dx*view.z,dy*view.z)>3)sgm.h=[dx,dy];tmp.cur=[p.x,p.y];draw();return}
  if(down.kind==='shape'){tmp.b=[p.x,p.y];if(e.shiftKey){const d=Math.max(Math.abs(p.x-tmp.a[0]),Math.abs(p.y-tmp.a[1]));tmp.b=[tmp.a[0]+Math.sign(p.x-tmp.a[0])*d,tmp.a[1]+Math.sign(p.y-tmp.a[1])*d]}draw();return}
  if(down.kind==='guide'){const z=ztCell();if(z&&z.f.guide){z.f.guide[down.i]=[p.x,p.y];draw()}return}
  if(down.kind==='rung'){const z=ztCell();if(z&&z.f.cols){const c=z.f.cols[down.ci];const r=c.rungs[down.ri];const q=railPoint(down.end?c.b:c.a,[p.x,p.y]);r[down.end*2]=q[0];r[down.end*2+1]=q[1];draw()}return}
});
vp.addEventListener('pointerup',e=>{if(!down)return;const p=ev(e);const d=down;down=null;vp.classList.remove('panning');
  if(d.kind==='move'||d.kind==='scale'){const m=tmp&&tmp.m;tmp=null;if(m&&(d.kind==='scale'||d.moved))change(()=>xformSel(m));else draw();return}
  if(d.kind==='marquee'){const a=tmp.a,b=tmp.b;tmp=null;const R={x:Math.min(a[0],b[0]),y:Math.min(a[1],b[1]),w:Math.abs(b[0]-a[0]),h:Math.abs(b[1]-a[1])};
    if(R.w*view.z>3||R.h*view.z>3){const ids=new Set(e.shiftKey?sel:[]);shapes(false).forEach(sh=>{if(tool==='direct')cellsOf(sh).forEach(c=>{if(overlap(c.b,R))ids.add(ensureEntry(sh,c).id)});else if(overlap(geo(sh.d).b,R))ids.add(topAncestor(sh.id).id)});sel=[...ids]}panels();draw();return}
  if(d.kind==='guide'){const z=ztCell();const eid=z&&z.f.e&&z.f.e.id;const to=z&&z.f.guide?z.f.guide[d.i].slice():null;tmp=null;doc=JSON.parse(d.snap);reindex();const e0=eid&&node(eid);const from=e0&&e0.guide&&e0.guide[d.i]?e0.guide[d.i].slice():d.from;if(eid&&to&&from)fitGuide(eid,d.i,from,to);else draw();return}
  if(d.kind==='rung'){const z=ztCell();const now=z&&z.f.e?JSON.stringify(z.f.e.cols):null;const eid=z&&z.f.e&&z.f.e.id;tmp=null;doc=JSON.parse(d.snap);reindex();if(eid&&now)change(()=>{node(eid).cols=JSON.parse(now)});return}
  if(d.kind==='shape'){const a=tmp.a,b=tmp.b;tmp=null;if(!b||Math.hypot((b[0]-a[0])*view.z,(b[1]-a[1])*view.z)<6){draw();return}const x=Math.min(a[0],b[0]),y=Math.min(a[1],b[1]),w=Math.abs(b[0]-a[0]),h=Math.abs(b[1]-a[1]);const it=tool==='rect'?new paper.Path.Rectangle({rectangle:[x,y,w,h],insert:false}):new paper.Path.Ellipse({rectangle:[x,y,w,h],insert:false});addShape(itemD(it),tool==='rect'?'Rectangle':'Ellipse');return}
  if(d.kind==='penhandle'||d.kind==='pan'){draw()}});
vp.addEventListener('wheel',e=>{e.preventDefault();if(!doc)return;const p=ev(e);if(e.ctrlKey||e.metaKey)zoomAt(Math.exp(-e.deltaY*0.01),p.sx,p.sy);else{view.ox-=e.deltaX;view.oy-=e.deltaY;draw()}},{passive:false});
vp.addEventListener('pointerleave',()=>{if(!down&&(hover||hoverWall)){hover=null;hoverWall=null;draw()}});
function addShape(d,name){change(()=>{const sh=mkShape(name,d,doc.thread,'fill');sh.stitch=autoStitch(geo(d).rings);doc.children.push(sh);reindex();sel=[sh.id]})}
function finishPen(closed){const t=tmp;tmp=null;if(!t||t.segs.length<2){draw();return}
  const path=new paper.Path({insert:false});t.segs.forEach(sg=>{const seg=new paper.Segment(new paper.Point(sg.p[0],sg.p[1]));if(sg.h){seg.handleOut=new paper.Point(sg.h[0],sg.h[1]);seg.handleIn=new paper.Point(-sg.h[0],-sg.h[1])}path.add(seg)});
  if(closed){path.closed=true;addShape(path.pathData,'Pen shape')}else change(()=>{const sh=mkShape('Line',path.pathData,doc.thread,'run',{line:true});doc.children.push(sh);reindex();sel=[sh.id]})}

/* =====================================================================
   keyboard
   ===================================================================== */
const TOOLKEY={v:'select',a:'direct',k:'fill',p:'pen',m:'rect',l:'ellipse',z:'angle',h:'hand'};
window.addEventListener('keydown',e=>{if(!doc)return;const t=e.target;if(t&&(t.tagName==='INPUT'||t.tagName==='SELECT'||t.isContentEditable))return;const k=e.key.toLowerCase(),mod=e.metaKey||e.ctrlKey;
  if(e.key===' '){spaceDown=true;vp.classList.add('pan');e.preventDefault();return}
  if(mod&&k==='z'){e.preventDefault();e.shiftKey?redo():undo();return}
  if(mod&&k==='0'){e.preventDefault();home();return}
  if(mod&&k==='g'){e.preventDefault();e.shiftKey?ungroupSel():groupSel();return}
  if(mod&&k==='d'){e.preventDefault();dupSel();return}
  if(mod&&k==='a'){e.preventDefault();sel=doc.children.map(n=>n.id);panels();draw();return}
  if(mod)return;
  // Esc drops what you're doing (or what's picked) and keeps the tool in your hand
  if(k==='escape'){if(tmp){tmp=null}else{sel=[];zt=null}closePops();hint();panels();draw();return}
  if(k==='enter'){if(tmp&&tmp.kind==='pen'){finishPen(false);return}}
  if(k==='delete'||k==='backspace'){e.preventDefault();delSel();return}
  if(k==='y'){setTool(e.shiftKey?'slice':'wall');return}
  if(k==='j'){joinSel();return}
  if(TOOLKEY[k]){setTool(TOOLKEY[k]);return}
  if(k.startsWith('arrow')&&wholeShapes().length){e.preventDefault();const st=e.shiftKey?5:0.5;const m=new paper.Matrix().translate(k==='arrowleft'?-st:k==='arrowright'?st:0,k==='arrowup'?-st:k==='arrowdown'?st:0);change(()=>xformSel(m))}});
window.addEventListener('keyup',e=>{if(e.key===' '){spaceDown=false;vp.classList.remove('pan')}});
const HINTS={select:'<b>Select (V)</b>: click a shape (a group picks whole, like Cricut). Double-click or Cmd-click for one section. Drag corners to resize: ZigZag re-does the stitches.',
  direct:'<b>Direct select (A)</b>: click one section, or one wall.',
  fill:'<b>Fill (K)</b>: hover to see the area, click to fill it with the thread at the bottom of the tools. In Outline view every line is a boundary, so overlaps become their own pockets.',
  pen:'<b>Pen (P)</b>: click for corners, drag for curves. Click the first point to close a shape, or double-click / Enter for a line.',
  rect:'<b>Rectangle (M)</b>: drag. Hold Shift for a square.',ellipse:'<b>Ellipse (L)</b>: drag. Hold Shift for a circle.',
  wall:'<b>Wall (Y)</b>: click a start point, then an end point. Click on a wall’s end to keep going. Hover a wall to pick it, switch it to a slice, or delete it.',
  slice:'<b>Slice (Shift Y)</b>: click two points across a shape. The cut-off part becomes its own piece.',
  angle:'<b>Angle (Z)</b>: click a section. Fill gets handles across it, satin gets handles on its columns. Drag them: the stitches follow. Click the line to add a handle, double-click one to remove it.',
  hand:'<b>Hand (H)</b>: drag to move around. Space does this with any tool.'};
function setTool(t){tool=t;tmp=null;hover=null;if(t!=='angle')zt=null;$$('.tool[data-tool]').forEach(b=>b.classList.toggle('on',b.dataset.tool===t));vp.className=['pen','rect','ellipse','wall','slice','angle'].includes(t)?'cross':t==='fill'?'fillc':t==='hand'?'pan':'';hint();draw()}
function hint(){let h=HINTS[tool]||'';if(tmp&&tmp.kind==='wall')h=`<b>${tmp.slice?'Slice':'Wall'}</b>: now click the end point. <b>Esc</b> drops it and keeps the tool.`;$('#hint').innerHTML=h}
