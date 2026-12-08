{
/* =====================================================================
   Stitch Studio, prototype 2
   The page is the drawing board; ZigZag's own engine (built for the web
   from simpsoka/zigzag) works out every stitch, in a background worker.
   ===================================================================== */
paper.setup(document.createElement('canvas'));
const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
const esc=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const PX2MM=25.4/72, Z100=96/25.4, PINK='#ff3ea5', RED='#e0262b', BLUE='#2563eb', O=1000;
const THREADS=/*THREADS*/;
const SAMPLE=/*SAMPLE*/;
const HOOPS=[{id:'4x4',n:'4 × 4 in',w:100,h:100},{id:'5x7',n:'5 × 7 in',w:130,h:180},{id:'6x10',n:'6 × 10 in',w:160,h:260},{id:'8x8',n:'8 × 8 in',w:200,h:200},{id:'8x15',n:'8 × 15 in',w:203,h:381}];
const UNITS={in:{mm:25.4,dp:2,minor:0.25,major:1},cm:{mm:10,dp:2,minor:0.5,major:1},mm:{mm:1,dp:1,minor:5,major:10}};
let FABRICS=[['standard','Standard (twill, denim, patches)'],['light-woven','Light woven (shirts, quilting cotton)'],['thin-cap','Thin cotton cap (unstructured)'],['structured-cap','Structured cap (buckram front)'],['knit','Knit (beanie, jersey, fleece)'],['performance-knit','Performance knit (polo, athletic)'],['pile','Towel and high pile (terry, sherpa)'],['leather','Leather and vinyl']];
/* ZigZag's stitch types, as the engine names them */
const STITCH=[['fill','Fill'],['satin','Satin'],['run','Run'],['contour','Contour'],['ripple','Ripple'],['meander','Meander'],['blanket','E-stitch'],['cross','Cross'],['none','None']];
const STITCH_N=Object.fromEntries(STITCH);

let uid=Date.now()%100000;const nid=p=>p+(uid++).toString(36);
let doc=null, sel=[], tool='select', vmode='thread';
const view={z:Z100,ox:0,oy:0};
const hist=[],redoS=[];
const IDX=new Map();
let hover=null, hoverWall=null, tmp=null, playIdx=-1, playing=false, spaceDown=false, zt=null;

function newDoc(){return{v:2,name:'Untitled',children:[],hoop:'8x15',orient:'portrait',fabric:'standard',overlaps:true,units:'in',quick:false,chart:'Brother',spm:600,my:[],thread:'#ffc600'}}

/* ---------------- colour ---------------- */
function rgbHex(c){const m=String(c).match(/[\d.]+/g);if(!m)return'#000000';return'#'+m.slice(0,3).map(v=>Math.round(+v).toString(16).padStart(2,'0')).join('')}
function hexRgb(h){h=String(h).replace('#','');if(h.length===3)h=h.split('').map(c=>c+c).join('');const n=parseInt(h,16)||0;return[(n>>16)&255,(n>>8)&255,n&255]}
function lin(c){c/=255;return c<=0.04045?c/12.92:Math.pow((c+0.055)/1.055,2.4)}
function lab(h){const[r,g,b]=hexRgb(h);const R=lin(r),Gg=lin(g),B=lin(b);let x=(R*.4124+Gg*.3576+B*.1805)/.95047,y=R*.2126+Gg*.7152+B*.0722,z=(R*.0193+Gg*.1192+B*.9505)/1.08883;const f=t=>t>.008856?Math.cbrt(t):7.787*t+16/116;x=f(x);y=f(y);z=f(z);return[116*y-16,500*(x-y),200*(y-z)]}
const dE=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1],a[2]-b[2]);
function chartList(){return doc.chart==='My threads'?doc.my.map(t=>[t[0],t[1],'']):(THREADS[doc.chart]||[])}
function nearest(h,list){list=list||chartList();if(!list.length)return null;const L=lab(h);let bi=0,bd=1e9;list.forEach((t,i)=>{const d=dE(L,lab(t[1]));if(d<bd){bd=d;bi=i}});return list[bi]}
function tname(h){const t=nearest(h);if(!t)return h.toUpperCase();return t[0]+(doc.chart==='Janome'&&t[2]?' '+t[2]:'')}
function lum(h){const[r,g,b]=hexRgb(h);return(.2126*r+.7152*g+.0722*b)/255}
function shade(h,k){const[r,g,b]=hexRgb(h);return`rgb(${r*k|0},${g*k|0},${b*k|0})`}

/* ---------------- document tree ----------------
   group  {id,type:'group',name,children,open,hidden}
   shape  {id,type:'shape',name,d,color,stitch,angle,lean,line,cut,border,open,hidden,
           walls:[{id,a,b}], seams:[{id,a,b,partner}], cells:[{id,seed,…settings}]}
   A shape's sections are worked out from its outline and its walls; what's
   set on one section is kept against a point inside it (its seed), so the
   setting stays with that section when the shape moves, grows or gets walls. */
function reindex(){IDX.clear();const walk=(list,parent)=>list.forEach(n=>{IDX.set(n.id,{n,parent,list});if(n.type==='group')walk(n.children,n);else{n.cells.forEach(c=>IDX.set(c.id,{n:c,parent:n,list:n.cells,kind:'cell'}));n.walls.forEach(w=>IDX.set(w.id,{n:w,parent:n,list:n.walls,kind:'wall'}));n.seams.forEach(w=>IDX.set(w.id,{n:w,parent:n,list:n.seams,kind:'seam'}))}});walk(doc.children,null)}
const node=id=>IDX.get(id)?.n;
const kindOf=id=>{const e=IDX.get(id);return e?(e.kind||e.n.type):null};
const parentOf=id=>IDX.get(id)?.parent;
function shapes(all){const out=[];const walk=(list,hid)=>list.forEach(n=>{const h=hid||n.hidden;if(n.type==='group')walk(n.children,h);else if(all||!h)out.push(n)});walk(doc.children,false);return out}
function shapesIn(n){if(!n)return[];if(n.type==='group')return n.children.flatMap(shapesIn);if(n.type==='shape')return[n];return[]}
function topAncestor(id){let e=IDX.get(id),last=e?.n;while(e&&e.parent){last=e.parent;e=IDX.get(e.parent.id)}return last}
function removeNode(id){const e=IDX.get(id);if(!e)return;const i=e.list.indexOf(e.n);if(i>=0)e.list.splice(i,1)}
function prune(){const walk=list=>{for(let i=list.length-1;i>=0;i--){const n=list[i];if(n.type==='group'){walk(n.children);if(!n.children.length)list.splice(i,1)}}};walk(doc.children);reindex();sel=sel.filter(id=>IDX.has(id))}
function mkShape(name,d,color,stitch,o){return Object.assign({id:nid('p'),type:'shape',name,d,color,stitch:stitch||'fill',angle:null,lean:null,line:false,cut:false,border:null,open:false,hidden:false,walls:[],seams:[],cells:[]},o||{})}

/* ---------------- geometry ---------------- */
function mkItem(d){const it=new paper.CompoundPath({pathData:d,insert:false});it.fillRule='evenodd';return it}
function itemD(it){return it.pathData||''}
function flatRings(it){const c=it.clone({insert:false});c.flatten(0.03);const cs=c.children?c.children:[c];return cs.filter(p=>p.segments.length>1).map(p=>p.segments.map(s=>[s.point.x,s.point.y]))}
function ringsBounds(rs){let a=1e9,b=1e9,c=-1e9,d=-1e9;for(const r of rs)for(const p of r){if(p[0]<a)a=p[0];if(p[1]<b)b=p[1];if(p[0]>c)c=p[0];if(p[1]>d)d=p[1]}return{x:a,y:b,w:c-a,h:d-b}}
const GC=new Map();
function geo(d){let g=GC.get(d);if(g)return g;const item=mkItem(d);const rings=flatRings(item);g={item,rings,p2d:new Path2D(d),b:ringsBounds(rings)};if(GC.size>900)GC.clear();GC.set(d,g);return g}
function pointIn(rs,x,y){let c=false;for(const r of rs){for(let i=0,j=r.length-1;i<r.length;j=i++){const a=r[i],b=r[j];if((a[1]>y)!==(b[1]>y)&&x<(b[0]-a[0])*(y-a[1])/(b[1]-a[1])+a[0])c=!c}}return c}
function segDist(a,b,p){const dx=b[0]-a[0],dy=b[1]-a[1],L=dx*dx+dy*dy;let t=L?((p[0]-a[0])*dx+(p[1]-a[1])*dy)/L:0;t=Math.max(0,Math.min(1,t));return Math.hypot(a[0]+t*dx-p[0],a[1]+t*dy-p[1])}
function projSeg(a,b,p){const dx=b[0]-a[0],dy=b[1]-a[1],L=dx*dx+dy*dy;let t=L?((p[0]-a[0])*dx+(p[1]-a[1])*dy)/L:0;t=Math.max(0,Math.min(1,t));return[a[0]+t*dx,a[1]+t*dy]}
function nearLine(rs,x,y,tol){for(const r of rs)for(let i=1;i<r.length;i++){if(segDist(r[i-1],r[i],[x,y])<tol)return true}return false}
function ringArea(r){let s=0;for(let i=0,j=r.length-1;i<r.length;j=i++)s+=(r[j][0]+r[i][0])*(r[j][1]-r[i][1]);return s/2}
function area(rs){let A=0;for(const r of rs)A+=ringArea(r);return Math.abs(A)}
function unionB(bs){bs=bs.filter(Boolean);if(!bs.length)return null;let a=1e9,b=1e9,c=-1e9,d=-1e9;bs.forEach(o=>{a=Math.min(a,o.x);b=Math.min(b,o.y);c=Math.max(c,o.x+o.w);d=Math.max(d,o.y+o.h)});return{x:a,y:b,w:c-a,h:d-b}}
const overlap=(a,b)=>a&&b&&a.x<b.x+b.w&&b.x<a.x+a.w&&a.y<b.y+b.h&&b.y<a.y+a.h;
const dist=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const deg=r=>r*180/Math.PI, rad=d=>d*Math.PI/180;
/* a point well inside a section (for its seed and labels) */
function interior(rs){const b=ringsBounds(rs);let best=null,bw=-1;for(let k=1;k<12;k++){const y=b.y+b.h*k/12;const xs=[];for(const r of rs)for(let i=0,j=r.length-1;i<r.length;j=i++){const a=r[i],c=r[j];if((a[1]>y)!==(c[1]>y))xs.push(a[0]+(y-a[1])*(c[0]-a[0])/(c[1]-a[1]))}xs.sort((p,q)=>p-q);for(let i=0;i+1<xs.length;i+=2){const w=xs[i+1]-xs[i];const score=w*(1-Math.abs(k-6)/12);if(score>bw){bw=score;best=[(xs[i]+xs[i+1])/2,y]}}}return best||[b.x+b.w/2,b.y+b.h/2]}
/* Clipper */
const CS=1000,CL=ClipperLib;
const toCl=rs=>rs.map(r=>r.map(p=>({X:Math.round(p[0]*CS),Y:Math.round(p[1]*CS)})));
const fromCl=ps=>ps.filter(p=>p.length>2).map(p=>p.map(q=>[q.X/CS,q.Y/CS]));
function clOp(subj,clip,type){const c=new CL.Clipper();c.AddPaths(toCl(subj),CL.PolyType.ptSubject,true);if(clip&&clip.length)c.AddPaths(toCl(clip),CL.PolyType.ptClip,true);const s=new CL.Paths();c.Execute(type,s,CL.PolyFillType.pftEvenOdd,CL.PolyFillType.pftNonZero);return fromCl(s)}
function clTree(subj,clip){const c=new CL.Clipper();c.AddPaths(toCl(subj),CL.PolyType.ptSubject,true);if(clip.length)c.AddPaths(toCl(clip),CL.PolyType.ptClip,true);const t=new CL.PolyTree();c.Execute(CL.ClipType.ctDifference,t,CL.PolyFillType.pftEvenOdd,CL.PolyFillType.pftNonZero);return CL.JS.PolyTreeToExPolygons(t).map(ex=>fromCl([ex.outer,...ex.holes]))}
function offsetR(rs,delta){const n=clOp(rs,null,CL.ClipType.ctUnion);const co=new CL.ClipperOffset(2,0.02*CS);co.AddPaths(toCl(n),CL.JoinType.jtRound,CL.EndType.etClosedPolygon);const s=new CL.Paths();co.Execute(s,delta*CS);return fromCl(s)}
const ringsD=(rs,dx=0,dy=0)=>rs.map(r=>'M'+r.map(p=>(+(p[0]+dx).toFixed(3))+' '+(+(p[1]+dy).toFixed(3))).join('L')+'Z').join('');
/* paper helpers */
function contours(it){return it.children?it.children.slice():[it]}
function depthOf(c,all){const p=c.firstSegment.point;let k=0;for(const o of all)if(o!==c&&o.contains(p))k++;return k}
function components(it){const cs=contours(it).filter(c=>c.segments.length>1&&Math.abs(c.area)>1e-4);const info=cs.map(c=>({c,dep:depthOf(c,cs),a:Math.abs(c.area)}));const outers=info.filter(o=>o.dep%2===0);
  return outers.map(o=>{const holes=info.filter(h=>h.dep===o.dep+1&&o.c.contains(h.c.firstSegment.point)&&!info.some(m=>m!==o&&m.dep===o.dep&&m.a<o.a&&m.c.contains(h.c.firstSegment.point)));const cp=new paper.CompoundPath({children:[o.c.clone({insert:false}),...holes.map(h=>h.c.clone({insert:false}))],insert:false});cp.fillRule='evenodd';return cp})}
function bool(a,b,op){const r=a[op](b,{insert:false});r.fillRule='evenodd';return r}
function unionItems(items){let r=null;for(const it of items){r=r?bool(r,it,'unite'):it.clone({insert:false})}return r}
function splitByChord(it,chord){const cs=contours(it).map(c=>c.clone({insert:false}));const p0=chord[0],p1=chord[chord.length-1];let ci=-1;
  for(let i=0;i<cs.length;i++){const a=cs[i].getNearestLocation(p0),b=cs[i].getNearestLocation(p1);if(a&&b&&a.point.getDistance(p0)<0.12&&b.point.getDistance(p1)<0.12){ci=i;break}}
  if(ci<0)return null;const c=cs[ci];if(depthOf(c,cs)%2)return null;const L=c.length,o0=c.getNearestLocation(p0).offset,o1=c.getNearestLocation(p1).offset;
  if(Math.abs(o0-o1)<1e-3||Math.abs(Math.abs(o0-o1)-L)<1e-3)return null;const A=c.clone({insert:false});A.splitAt(A.getLocationAt(Math.min(o0,L-1e-6)));const off=((o1-o0)%L+L)%L;const B=A.splitAt(A.getLocationAt(Math.min(off,A.length-1e-6)));if(!B)return null;
  const mid=chord.slice(1,-1);A.addSegments(mid.slice().reverse().map(p=>new paper.Segment(p)));A.closed=true;B.addSegments(mid.map(p=>new paper.Segment(p)));B.closed=true;if(Math.abs(A.area)<0.02||Math.abs(B.area)<0.02)return null;
  const ha=[],hb=[];cs.forEach((h,i)=>{if(i===ci)return;const pt=h.firstSegment.point;(A.contains(pt)?ha:hb).push(h)});const mk=(o,hs)=>{const cp=new paper.CompoundPath({children:[o,...hs],insert:false});cp.fillRule='evenodd';return cp};return[mk(A,ha),mk(B,hb)]}
function chordsFor(it,pts){const poly=new paper.Path({segments:pts,insert:false});
  const ext=(pA,pB)=>{const dir=pA.subtract(pB).normalize();if(!it.contains(pA))return null;const ray=new paper.Path({segments:[pA,pA.add(dir.multiply(3000))],insert:false});const xs=it.getIntersections(ray).map(l=>l.point).sort((a,b)=>a.getDistance(pA)-b.getDistance(pA));return xs[0]||null};
  if(pts.length>=2){const a=ext(pts[0],pts[1]);if(a)poly.insert(0,a);const b=ext(pts[pts.length-1],pts[pts.length-2]);if(b)poly.add(b)}
  const xs=it.getIntersections(poly).map(l=>({p:l.point,o:l.intersection.offset})).sort((a,b)=>a.o-b.o);const uniq=[];xs.forEach(x=>{if(!uniq.length||x.o-uniq[uniq.length-1].o>1e-4)uniq.push(x)});
  const cum=[0];for(let i=1;i<poly.segments.length;i++)cum.push(cum[i-1]+poly.segments[i].point.getDistance(poly.segments[i-1].point));const out=[];
  for(let k=0;k+1<uniq.length;k++){const a=uniq[k],b=uniq[k+1];const m=poly.getPointAt((a.o+b.o)/2);if(!m||!it.contains(m))continue;const ch=[a.p];poly.segments.forEach((s,i)=>{if(cum[i]>a.o+1e-6&&cum[i]<b.o-1e-6)ch.push(s.point)});ch.push(b.p);out.push(ch)}return out}
function sliceItem(it,a,b){const ch=chordsFor(it,[new paper.Point(a[0],a[1]),new paper.Point(b[0],b[1])]);if(!ch.length)return null;let parts=[it];for(const c of ch){for(let i=0;i<parts.length;i++){const r=splitByChord(parts[i],c);if(r){parts.splice(i,1,...r);break}}}parts=parts.flatMap(components).filter(p=>Math.abs(p.area)>0.02);return parts.length>1?{parts,chord:ch[0]}:null}

/* ---------------- sections of a shape ---------------- */
const CC=new Map();
function wallBand(w){const dx=w.b[0]-w.a[0],dy=w.b[1]-w.a[1],L=Math.hypot(dx,dy)||1,ux=dx/L,uy=dy/L,e=0.03,h=0.002,nx=-uy*h,ny=ux*h;const a=[w.a[0]-ux*e,w.a[1]-uy*e],b=[w.b[0]+ux*e,w.b[1]+uy*e];return[[a[0]+nx,a[1]+ny],[b[0]+nx,b[1]+ny],[b[0]-nx,b[1]-ny],[a[0]-nx,a[1]-ny]]}
function cellsOf(sh){const sig=sh.d+'|'+sh.walls.map(w=>w.a.join()+';'+w.b.join()).join('/');const c=CC.get(sh.id);if(c&&c.sig===sig)return c.cells;
  let cells;
  if(sh.line)cells=[{d:sh.d,rings:geo(sh.d).rings,line:true}];
  else if(!sh.walls.length)cells=components(geo(sh.d).item).map(cp=>{const d=itemD(cp);return{d,rings:geo(d).rings}});
  else cells=clTree(geo(sh.d).rings,sh.walls.map(wallBand)).map(rs=>({d:ringsD(rs),rings:rs}));
  cells=cells.filter(c=>c.line||area(c.rings)>0.01);
  cells.forEach((c,i)=>{c.i=i;c.b=ringsBounds(c.rings);c.ip=interior(c.rings);c.sig=Math.round(area(c.rings)*10)+':'+[c.b.x,c.b.y,c.b.w,c.b.h].map(v=>v.toFixed(1)).join(',')});
  if(CC.size>600)CC.clear();CC.set(sh.id,{sig,cells});return cells}
function entryFor(sh,cell){if(cell.line)return sh.cells[0]||null;return sh.cells.find(e=>e.seed&&pointIn(cell.rings,e.seed[0],e.seed[1]))||null}
function ensureEntry(sh,cell){let e=entryFor(sh,cell);if(!e){e={id:nid('c'),seed:cell.ip.slice()};sh.cells.push(e);IDX.set(e.id,{n:e,parent:sh,list:sh.cells,kind:'cell'})}return e}
function cellOfEntry(sh,e){return cellsOf(sh).find(c=>c.line||pointIn(c.rings,e.seed[0],e.seed[1]))||null}
const has=(o,k)=>o&&Object.prototype.hasOwnProperty.call(o,k);
function eff(sh,cell){const e=entryFor(sh,cell);const g=k=>has(e,k)?e[k]:sh[k];
  const cols=e&&e.cols&&e.colsSig===cell.sig?e.cols:null;
  return{e,stitch:sh.line?(g('stitch')==='none'?'none':'run'):g('stitch'),color:g('color'),angle:g('angle'),lean:g('lean'),guide:e&&e.guide?e.guide:null,cols}}
/* which section is under a point (topmost visible shape first) */
function hitCell(x,y,tolPx=4){const ss=shapes(false);const tol=tolPx/view.z;for(let i=ss.length-1;i>=0;i--){const sh=ss[i];const g=geo(sh.d);if(x<g.b.x-tol||x>g.b.x+g.b.w+tol||y<g.b.y-tol||y>g.b.y+g.b.h+tol)continue;
  if(sh.line){if(nearLine(g.rings,x,y,tol*2))return{sh,cell:cellsOf(sh)[0]};continue}
  if(!pointIn(g.rings,x,y))continue;const cs=cellsOf(sh);const c=cs.find(c=>pointIn(c.rings,x,y))||cs.reduce((best,c)=>{const d=Math.hypot(c.ip[0]-x,c.ip[1]-y);return!best||d<best.d?{c,d}:best},null)?.c;if(c)return{sh,cell:c}}return null}

/* ---------------- selection helpers ---------------- */
function selShapes(){const m=new Map();sel.forEach(id=>{const k=kindOf(id);if(k==='group'||k==='shape')shapesIn(node(id)).forEach(s=>m.set(s.id,s));else if(k==='cell'){const p=parentOf(id);m.set(p.id,p)}});return[...m.values()]}
function wholeShapes(){const m=new Map();sel.forEach(id=>{const k=kindOf(id);if(k==='group'||k==='shape')shapesIn(node(id)).forEach(s=>m.set(s.id,s))});return[...m.values()]}
/* the sections the stitch panel works on: [{sh,cell,e,whole}] */
function selCells(){const out=[];const seen=new Set();sel.forEach(id=>{const k=kindOf(id);
  if(k==='group'||k==='shape')shapesIn(node(id)).forEach(sh=>cellsOf(sh).forEach(c=>{const key=sh.id+'#'+c.i;if(!seen.has(key)){seen.add(key);out.push({sh,cell:c,whole:true})}}));
  else if(k==='cell'){const sh=parentOf(id);const e=node(id);const c=cellOfEntry(sh,e);if(c){const key=sh.id+'#'+c.i;if(!seen.has(key)){seen.add(key);out.push({sh,cell:c,e,whole:false})}}}});return out}
const selWall=()=>{const w=sel.filter(id=>kindOf(id)==='wall'||kindOf(id)==='seam');return w.length===1?w[0]:null};
function selB(){const ws=wholeShapes();if(ws.length)return unionB(ws.map(sh=>geo(sh.d).b));const cs=selCells();if(cs.length)return unionB(cs.map(o=>o.cell.b));return null}
