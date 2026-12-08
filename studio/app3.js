
/* =====================================================================
   history
   ===================================================================== */
function snapshot(){return JSON.stringify(doc)}
function change(fn,keepSel){hist.push(snapshot());if(hist.length>80)hist.shift();redoS.length=0;fn();after()}
function after(){prune();save();panels();draw();replan()}
function undo(){if(!hist.length)return;redoS.push(snapshot());doc=JSON.parse(hist.pop());reindex();sel=sel.filter(id=>IDX.has(id));zt=null;panels();draw();replan()}
function redo(){if(!redoS.length)return;hist.push(snapshot());doc=JSON.parse(redoS.pop());reindex();sel=sel.filter(id=>IDX.has(id));zt=null;panels();draw();replan()}
function save(){try{localStorage.setItem('stitchstudio.v2',snapshot())}catch(e){}}

/* =====================================================================
   import: stacked layers in SVG order, same colours united, never broken up
   ===================================================================== */
function leafD(el){const t=el.tagName.toLowerCase(),A=n=>parseFloat(el.getAttribute(n))||0;
  if(t==='path')return el.getAttribute('d');
  if(t==='rect'){const x=A('x'),y=A('y'),w=A('width'),h=A('height');return`M${x} ${y}h${w}v${h}h${-w}Z`}
  if(t==='circle'){const cx=A('cx'),cy=A('cy'),r=A('r');return`M${cx-r} ${cy}a${r} ${r} 0 1 0 ${2*r} 0a${r} ${r} 0 1 0 ${-2*r} 0Z`}
  if(t==='ellipse'){const cx=A('cx'),cy=A('cy'),rx=A('rx'),ry=A('ry');return`M${cx-rx} ${cy}a${rx} ${ry} 0 1 0 ${2*rx} 0a${rx} ${ry} 0 1 0 ${-2*rx} 0Z`}
  if(t==='polygon'||t==='polyline'){const n=(el.getAttribute('points')||'').trim().split(/[\s,]+/).map(Number);let d='';for(let i=0;i+1<n.length;i+=2)d+=(i?'L':'M')+n[i]+' '+n[i+1];return d+(t==='polygon'?'Z':'')}
  if(t==='line')return`M${A('x1')} ${A('y1')}L${A('x2')} ${A('y2')}`;return null}
function isRingRs(rs){if(rs.length!==2)return false;const[a,b]=Math.abs(ringArea(rs[0]))>Math.abs(ringArea(rs[1]))?rs:[rs[1],rs[0]];return pointIn([a],b[0][0],b[0][1])&&Math.abs(ringArea(b))>0.25*Math.abs(ringArea(a))}
/* narrow parts get satin, wide ones fill: the starting point; she changes it on the right */
function widthP90(rs){const b=ringsBounds(rs);const ws=[];const ang=[0,Math.PI/2,Math.PI/4,-Math.PI/4];let best=1e9;ang.forEach(a=>{const u=[Math.cos(a),Math.sin(a)],n=[-u[1],u[0]];let mn=1e9,mx=-1e9;rs.forEach(r=>r.forEach(p=>{const v=p[0]*n[0]+p[1]*n[1];mn=Math.min(mn,v);mx=Math.max(mx,v)}));const w=[];for(let off=mn+0.25;off<mx;off+=0.5){const ts=[];rs.forEach(r=>{for(let i=0,j=r.length-1;i<r.length;j=i++){const A=r[i],B=r[j];const da=A[0]*n[0]+A[1]*n[1]-off,db=B[0]*n[0]+B[1]*n[1]-off;if((da>0)!==(db>0)){const ta=A[0]*u[0]+A[1]*u[1],tb=B[0]*u[0]+B[1]*u[1];ts.push(ta+(tb-ta)*da/(da-db))}}});ts.sort((p,q)=>p-q);for(let i=0;i+1<ts.length;i+=2)w.push(ts[i+1]-ts[i])}w.sort((p,q)=>p-q);if(w.length){const v=w[Math.floor(w.length*0.5)];if(v<best)best=v}});return best}
function perim(rs){let L=0;rs.forEach(r=>{for(let i=0,j=r.length-1;i<r.length;j=i++)L+=dist(r[i],r[j])});return L}
function autoStitch(rs){if(isRingRs(rs))return'satin';if(rs.length>1)return'fill';const w=2*area(rs)/(perim(rs)||1);return w<=4.5?'satin':'fill'}
function importSVG(text,name){
  const host=document.createElement('div');host.style.cssText='position:absolute;left:-20000px;top:0;visibility:hidden;pointer-events:none';
  const parsed=new DOMParser().parseFromString(text,'image/svg+xml');const svg0=parsed.querySelector('svg');if(!svg0)throw new Error('No SVG found in that file');
  parsed.querySelectorAll('script,foreignObject').forEach(e=>e.remove());host.appendChild(document.importNode(svg0,true));document.body.appendChild(host);
  const svg=host.querySelector('svg');const vb=svg.viewBox.baseVal;if(vb&&vb.width){svg.setAttribute('width',vb.width);svg.setAttribute('height',vb.height)}
  const skip=new Set(['defs','style','title','desc','metadata','clippath','mask','symbol','lineargradient','radialgradient']);
  const leaves=el=>{const t=el.tagName.toLowerCase();if(skip.has(t))return[];if(t==='g'||t==='a'||t==='svg')return[...el.children].flatMap(leaves);return leafD(el)?[el]:[]};
  const tops=[...svg.children].filter(e=>!skip.has(e.tagName.toLowerCase()));
  const used={};const nameFor=(c,ring)=>{let n=nearest(c,THREADS.Brother)?.[0]||'Colour';if(ring)n+=' border';used[n]=(used[n]||0)+1;return used[n]>1?n+' '+used[n]:n};
  const out=[];
  tops.forEach(top=>{const lv=leaves(top);if(!lv.length)return;const byC=new Map();
    lv.forEach(el=>{const cs=getComputedStyle(el);let fill=cs.fill,line=false;if(!fill||fill==='none'){if(cs.stroke&&cs.stroke!=='none'){fill=cs.stroke;line=true}else return}
      if(/url\(/.test(fill))fill='rgb(128,128,128)';const c=rgbHex(fill);let it=mkItem(leafD(el));const m=el.getCTM();if(m)it.transform(new paper.Matrix(m.a,m.b,m.c,m.d,m.e,m.f));it.transform(new paper.Matrix(PX2MM,0,0,PX2MM,0,0));
      if(!line){try{const r=it.resolveCrossings();it=r||it;it.reorient(cs.fillRule!=='evenodd',true);it.fillRule='evenodd'}catch(e){}}
      const k=c+(line?'L':'');if(!byC.has(k))byC.set(k,{c,line,items:[]});byC.get(k).items.push(it)});
    const made=[...byC.values()].map(g=>{
      if(g.line)return mkShape(nameFor(g.c)+' line',g.items.map(itemD).join(''),g.c,'run',{line:true});
      const u=unionItems(g.items);const comps=components(u);const rsAll=flatRings(u);const ring=comps.length===1&&isRingRs(rsAll);
      const sh=mkShape(nameFor(g.c,ring),itemD(u),g.c,'fill');
      // each part starts as satin or fill by its width; the shape keeps the most common one
      const picks=comps.map(cp=>{const rs=flatRings(cp);return{st:autoStitch(rs),a:area(rs),rs}});const tally={};picks.forEach(p=>tally[p.st]=(tally[p.st]||0)+p.a);
      sh.stitch=Object.entries(tally).sort((a,b)=>b[1]-a[1])[0]?.[0]||'fill';
      picks.forEach(p=>{if(p.st!==sh.stitch)sh.cells.push({id:nid('c'),seed:interior(p.rs),stitch:p.st})});
      return sh});
    if(made.length===1)out.push(made[0]);else if(made.length)out.push({id:nid('g'),type:'group',name:'Group',children:made,open:true,hidden:false})});
  host.remove();
  if(!out.length)throw new Error('No filled shapes found in that SVG');
  doc.children.push(...out);reindex();
  const ss=out.flatMap(shapesIn);const b=unionB(ss.map(s=>geo(s.d).b));if(b){const m=new paper.Matrix().translate(-(b.x+b.w/2),-(b.y+b.h/2));ss.forEach(s=>xformShape(s,m))}
  if(name&&doc.name==='Untitled')doc.name=name;sel=out.map(n=>n.id)}
function loadSample(keep){doc=newDoc();doc.name='Nashville 1';importSVG(SAMPLE,'Nashville 1');sel=[];reindex();if(!keep){hist.length=0;redoS.length=0}}

/* =====================================================================
   transforms: everything that belongs to a shape moves with it
   ===================================================================== */
function tp(m,p){const q=m.transform(new paper.Point(p[0],p[1]));return[q.x,q.y]}
function xformShape(sh,m){const it=mkItem(sh.d);it.transform(m);sh.d=itemD(it);
  sh.walls.forEach(w=>{w.a=tp(m,w.a);w.b=tp(m,w.b)});sh.seams.forEach(w=>{w.a=tp(m,w.a);w.b=tp(m,w.b)});
  const rot=v=>{if(v==null)return v;const a=tp(m,[0,0]),b=tp(m,[Math.cos(rad(v)),Math.sin(rad(v))]);return((deg(Math.atan2(b[1]-a[1],b[0]-a[0]))%180)+180)%180};
  if(sh.angle!=null)sh.angle=rot(sh.angle);
  sh.cells.forEach(e=>{e.seed=tp(m,e.seed);if(has(e,'angle')&&e.angle!=null)e.angle=rot(e.angle);if(e.guide)e.guide=e.guide.map(p=>tp(m,p));if(e.cols)e.cols.forEach(c=>{c.a=c.a.map(p=>tp(m,p));c.b=c.b.map(p=>tp(m,p));c.rungs=c.rungs.map(r=>[...tp(m,[r[0],r[1]]),...tp(m,[r[2],r[3]])])})});
  if(sh.border){const b=mkItem(sh.border.base);b.transform(m);sh.border.base=itemD(b)}
  // the columns still belong to the same section after it moves
  CC.delete(sh.id);const cs=cellsOf(sh);sh.cells.forEach(e=>{if(e.cols){const c=cs.find(c=>pointIn(c.rings,e.seed[0],e.seed[1]));if(c)e.colsSig=c.sig}})}
function xformSel(m){wholeShapes().forEach(sh=>xformShape(sh,m))}

/* =====================================================================
   Fill (K): click any pocket to fill it with thread. Every line is a
   boundary here (like a paint bucket): where shapes overlap, the pocket is
   just the part you click.
   ===================================================================== */
const PK=new Map();
function pocketAt(x,y){const ss=shapes(false).filter(s=>!s.line);const all=[];ss.forEach(sh=>cellsOf(sh).forEach(c=>all.push({sh,c})));
  const inside=all.filter(o=>x>=o.c.b.x&&x<=o.c.b.x+o.c.b.w&&y>=o.c.b.y&&y<=o.c.b.y+o.c.b.h&&pointIn(o.c.rings,x,y));if(!inside.length)return null;const top=inside[inside.length-1];
  if(vmode!=='outline'){// the part of the section you can see: shapes on top of it are its boundaries
    const above=all.slice(all.indexOf(top)+1).filter(o=>o.sh!==top.sh&&overlap(o.c.b,top.c.b));const key='v'+top.sh.id+top.c.sig+above.map(o=>o.sh.id+o.c.sig).join(',');let v=PK.get(key);
    if(!v){let r=mkItem(top.c.d);above.forEach(o=>r=bool(r,mkItem(o.c.d),'subtract'));v={d:itemD(r)};PK.set(key,v)}return{d:v.d,top,whole:true}}
  const key=inside.map(o=>o.sh.id+o.c.sig).join(',');let pk=PK.get(key);
  if(!pk){let r=mkItem(inside[0].c.d);inside.slice(1).forEach(o=>r=bool(r,mkItem(o.c.d),'intersect'));const rb=r.bounds;const R={x:rb.x,y:rb.y,w:rb.width,h:rb.height};
    all.forEach(o=>{if(inside.includes(o)||!overlap(o.c.b,R))return;r=bool(r,mkItem(o.c.d),'subtract')});pk=components(r).map(c=>{const d=itemD(c);return{d,rings:flatRings(c)}});PK.set(key,pk);if(PK.size>200)PK.clear()}
  const p=pk.find(c=>pointIn(c.rings,x,y));if(!p)return null;
  const whole=Math.abs(area(p.rings)-area(top.c.rings))<0.01*area(top.c.rings)+0.05;return{d:p.d,rings:p.rings,top,whole}}
function fillPocket(pk){if(!pk)return;
  if(pk.whole){change(()=>{const sh=node(pk.top.sh.id);const c=cellsOf(sh).find(c=>c.sig===pk.top.c.sig)||pk.top.c;const e=ensureEntry(sh,c);e.color=doc.thread;if(eff(sh,c).stitch==='none')e.stitch=autoStitch(c.rings);sel=[e.id]});return}
  change(()=>{const st=autoStitch(pk.rings);const sh=mkShape('Filled area',pk.d,doc.thread,st);doc.children.push(sh);reindex();sel=[sh.id]});toast('Filled that pocket with thread: it sits on top as its own piece')}

/* =====================================================================
   walls (Y) and slices (Shift Y)
   ===================================================================== */
function snapPt(x,y,only){const tol=10/view.z;const cand=only?[only]:shapes(false).filter(s=>!s.line&&overlap(geo(s.d).b,{x:x-tol,y:y-tol,w:tol*2,h:tol*2}));let best=null;
  for(const sh of cand)for(const w of sh.walls)for(const p of[w.a,w.b]){const d=dist(p,[x,y]);if(d<tol&&(!best||d<best.d))best={p:p.slice(),d,kind:'end',sh,w}}
  if(best)return best;
  for(const sh of cand){const q=geo(sh.d).item.getNearestPoint(new paper.Point(x,y));if(!q)continue;const d=Math.hypot(q.x-x,q.y-y);if(d<tol&&(!best||d<best.d))best={p:[q.x,q.y],d,kind:'edge',sh}}
  for(const sh of cand)for(const w of sh.walls){const q=projSeg(w.a,w.b,[x,y]);const d=dist(q,[x,y]);if(d<tol*0.8&&(!best||d<best.d-1e-9))best={p:q,d,kind:'wall',sh,w}}
  return best||{p:[x,y],d:0,kind:'free',sh:null}}
function shapeForWall(a,b,pref){const m=[(a[0]+b[0])/2,(a[1]+b[1])/2];if(pref&&pointIn(geo(pref.d).rings,m[0],m[1]))return pref;const ws=wholeShapes();const ss=(ws.length?ws:shapes(false)).filter(s=>!s.line);for(let i=ss.length-1;i>=0;i--)if(pointIn(geo(ss[i].d).rings,m[0],m[1]))return ss[i];return pref||null}
function addWall(a,b,pref){const sh=shapeForWall(a,b,pref);if(!sh){toast('A wall goes across a shape: start it on one');return}
  const before=cellsOf(sh).length;let wid;change(()=>{const s=node(sh.id);const w={id:nid('w'),a,b};s.walls.push(w);wid=w.id;reindex();sel=[s.id]});
  const n=cellsOf(node(sh.id)).length;toast(n>before?`Wall added: ${n} sections`:'Wall added. Click its end to keep going until it closes off a section.')}
function doSlice(sh,a,b,quiet){const r=sliceItem(geo(sh.d).item,a,b);if(!r){if(!quiet)toast('A slice has to go all the way across the shape');return false}
  const parts=r.parts.sort((p,q)=>Math.abs(q.area)-Math.abs(p.area));const sa=[r.chord[0].x,r.chord[0].y],sb=[r.chord[r.chord.length-1].x,r.chord[r.chord.length-1].y];
  change(()=>{const s=node(sh.id);const keep=parts[0];const within=(it,p)=>it.contains(new paper.Point(p[0],p[1]));
    const made=parts.slice(1).map((pt,i)=>{const ns=mkShape(s.name+' slice'+(parts.length>2?' '+(i+1):''),itemD(pt),s.color,s.stitch,{angle:s.angle,lean:s.lean,cut:s.cut});
      ns.walls=s.walls.filter(w=>within(pt,[(w.a[0]+w.b[0])/2,(w.a[1]+w.b[1])/2])).map(w=>({...w,id:nid('w')}));ns.cells=s.cells.filter(e=>within(pt,e.seed)).map(e=>({...JSON.parse(JSON.stringify(e)),id:nid('c')}));return ns});
    s.walls=s.walls.filter(w=>within(keep,[(w.a[0]+w.b[0])/2,(w.a[1]+w.b[1])/2]));s.cells=s.cells.filter(e=>within(keep,e.seed));s.d=itemD(keep);
    made.forEach(ns=>{const id=nid('m');s.seams.push({id,a:sa,b:sb,partner:ns.id});ns.seams.push({id:nid('m'),a:sa,b:sb,partner:s.id})});
    const e=IDX.get(s.id);e.list.splice(e.list.indexOf(s)+1,0,...made);reindex();sel=[made[0].id]});
  if(!quiet)toast('Sliced off into its own piece. Hover the cut to switch it back to a wall.');return true}
function partnerSeam(sh,seam){const p=node(seam.partner);if(!p)return null;return p.seams.find(m=>m.partner===sh.id&&dist(m.a,seam.a)+dist(m.b,seam.b)<0.5)||null}
function mergeSeam(seamId,asWall){const sh=parentOf(seamId),seam=node(seamId);const p=node(seam.partner);if(!p){change(()=>removeNode(seamId));return}
  const gap=geo(sh.d).item.getIntersections(geo(p.d).item).length;const touching=[seam.a,seam.b].every(q=>{const a=geo(sh.d).item.getNearestPoint(new paper.Point(q[0],q[1])),b=geo(p.d).item.getNearestPoint(new paper.Point(q[0],q[1]));return a&&b&&a.getDistance(b)<0.3});
  if(!touching){toast('These two pieces have moved apart, so they can’t join back');return}
  change(()=>{const s=node(sh.id),q=node(p.id);s.d=itemD(unionItems([mkItem(s.d),mkItem(q.d)]));s.walls.push(...q.walls);s.cells.push(...q.cells);if(asWall)s.walls.push({id:nid('w'),a:seam.a,b:seam.b});
    s.seams=s.seams.filter(m=>m.id!==seamId);s.seams.push(...q.seams.filter(m=>m.partner!==s.id));q.seams.filter(m=>m.partner!==s.id).forEach(m=>{const o=node(m.partner);if(o)o.seams.forEach(x=>{if(x.partner===q.id)x.partner=s.id})});removeNode(q.id);reindex();sel=[s.id]});
  toast(asWall?'Back in one piece, with a wall where the slice was':'Back in one piece')}
function wallToSlice(wid){const sh=parentOf(wid),w=node(wid);const r=sliceItem(geo(sh.d).item,w.a,w.b);if(!r){toast('This wall doesn’t reach across the shape on its own, so it can’t become a slice');return}
  const s=node(sh.id);s.walls=s.walls.filter(x=>x.id!==wid);reindex();doSlice(s,w.a,w.b)}
function deleteWall(id){const k=kindOf(id);if(k==='seam'){mergeSeam(id,false);return}const sh=parentOf(id);
  change(()=>{const s=node(sh.id);s.walls=s.walls.filter(w=>w.id!==id);
    // the sections it separated heal into one: keep the first one's settings
    CC.delete(s.id);const cs=cellsOf(s);const seen=new Set();s.cells=s.cells.filter(e=>{const c=cs.find(c=>pointIn(c.rings,e.seed[0],e.seed[1]));if(!c)return false;if(seen.has(c.i))return false;seen.add(c.i);return true});reindex();sel=[s.id]});toast('Wall deleted: the shape healed')}
function wallAt(x,y){const tol=6/view.z;let best=null;shapes(false).forEach(sh=>{sh.walls.forEach(w=>{const d=segDist(w.a,w.b,[x,y]);if(d<tol&&(!best||d<best.d))best={id:w.id,d}});sh.seams.forEach(w=>{const d=segDist(w.a,w.b,[x,y]);if(d<tol&&(!best||d<best.d))best={id:w.id,d}})});return best?best.id:null}

/* =====================================================================
   Join (J), Border, Pathfinder, Align, Delete, Group
   ===================================================================== */
function joinSel(){const cs=selCells().filter(o=>!o.whole);const byShape=new Map();cs.forEach(o=>{if(!byShape.has(o.sh.id))byShape.set(o.sh.id,[]);byShape.get(o.sh.id).push(o)});
  if(cs.length>=2&&byShape.size===1){const sh=cs[0].sh;const want=new Set(cs.map(o=>o.cell.i));const cells=cellsOf(sh);const at=(p)=>{const c=cells.find(c=>pointIn(c.rings,p[0],p[1]));return c?c.i:-1};
    const drop=sh.walls.filter(w=>{for(const t of[0.2,0.5,0.8]){const m=[w.a[0]+(w.b[0]-w.a[0])*t,w.a[1]+(w.b[1]-w.a[1])*t];const L=dist(w.a,w.b)||1;const n=[-(w.b[1]-w.a[1])/L*0.06,(w.b[0]-w.a[0])/L*0.06];const i=at([m[0]+n[0],m[1]+n[1]]),j=at([m[0]-n[0],m[1]-n[1]]);if(i!==j&&want.has(i)&&want.has(j))return true}return false});
    if(!drop.length){toast('Those sections don’t share a wall');return}
    change(()=>{const s=node(sh.id);const keepE=cs[0].e;s.walls=s.walls.filter(w=>!drop.includes(w)&&!drop.some(d=>d.id===w.id));const others=new Set(cs.slice(1).map(o=>o.e&&o.e.id).filter(Boolean));s.cells=s.cells.filter(e=>!others.has(e.id));reindex();sel=keepE?[keepE.id]:[s.id]});toast('Joined into one section');return}
  const ss=selShapes().filter(s=>!s.line);if(ss.length<2){toast('Pick two sections of a shape (A), or two shapes, to join');return}
  const all=shapes(true);ss.sort((a,b)=>all.indexOf(a)-all.indexOf(b));
  change(()=>{const base=node(ss[0].id);base.d=itemD(unionItems(ss.map(s=>mkItem(s.d))));ss.slice(1).forEach(s=>{const q=node(s.id);base.walls.push(...q.walls);base.cells.push(...q.cells.map(e=>has(e,'color')?e:{...e,color:q.color}));removeNode(q.id)});reindex();sel=[base.id]});toast('Joined into one shape')}
function ringOf(rs,w){return clOp(offsetR(rs,w/2),offsetR(rs,-w/2),CL.ClipType.ctDifference)}
function makeBorder(src){src=src||wholeShapes()[0]||shapes(true).find(s=>!s.line);if(!src){toast('Add a shape first');return}
  change(()=>{const d=ringsD(ringOf(geo(src.d).rings,3));const sh=mkShape(src.name+' border',d,doc.thread,'satin',{border:{base:d,delta:0}});doc.children.push(sh);reindex();sel=[sh.id]});toast('Border ring added on top. Change its width on the right.')}
function setBorderDelta(sh,delta){const rs=geo(sh.border.base).rings;sh.border.delta=delta;sh.d=Math.abs(delta)<1e-3?sh.border.base:ringsD(offsetR(rs,delta/2))}
function pathfinder(op){const ps=wholeShapes().filter(s=>!s.line);if(ps.length<2){toast('Select two or more shapes');return}
  const all=shapes(true);ps.sort((a,b)=>all.indexOf(a)-all.indexOf(b));const items=ps.map(s=>mkItem(s.d));let res=[];
  if(op==='unite')res=[unionItems(items)];
  else if(op==='minus'){let r=items[0];items.slice(1).forEach(it=>r=bool(r,it,'subtract'));res=[r]}
  else if(op==='intersect'){let r=items[0];items.slice(1).forEach(it=>r=bool(r,it,'intersect'));res=[r]}
  else if(op==='exclude'){let r=items[0];items.slice(1).forEach(it=>r=bool(r,it,'exclude'));res=[r]}
  else if(op==='divide'){let cells=[items[0]];items.slice(1).forEach(it=>{const next=[];let rest=it.clone({insert:false});cells.forEach(c=>{next.push(bool(c,it,'intersect'),bool(c,it,'subtract'));rest=bool(rest,c,'subtract')});next.push(rest);cells=next});res=cells}
  const comps=res.flatMap(components).filter(c=>Math.abs(c.area)>0.02);if(!comps.length){toast('Nothing left after that');return}
  change(()=>{const base=node(ps[0].id);
    if(op==='divide'){const e=IDX.get(base.id);const made=comps.map((c,i)=>mkShape(base.name+' '+(i+1),itemD(c),base.color,base.stitch));e.list.splice(e.list.indexOf(base),1,...made);ps.slice(1).forEach(p=>removeNode(p.id));reindex();sel=made.map(m=>m.id)}
    else{base.d=itemD(unionItems(comps));base.walls=[];base.seams=[];base.cells=[];ps.slice(1).forEach(p=>removeNode(p.id));reindex();sel=[base.id]}})}
function hoopRect(){const h=HOOPS.find(o=>o.id===doc.hoop)||HOOPS[4];let w=h.w,hh=h.h;if(doc.orient==='landscape')[w,hh]=[hh,w];return{x:-w/2,y:-hh/2,w,h:hh,n:h.n}}
function align(k){const nodes=sel.map(node).filter(n=>n&&(n.type==='group'||n.type==='shape'));if(!nodes.length)return;const H=hoopRect();
  const bs=nodes.map(n=>({n,b:unionB(shapesIn(n).map(s=>geo(s.d).b))}));const all=nodes.length===1||k==='hoop'?H:unionB(bs.map(o=>o.b));
  change(()=>{const mv=(n,dx,dy)=>{const m=new paper.Matrix().translate(dx,dy);shapesIn(node(n.id)).forEach(s=>xformShape(s,m))};
    if(k==='hoop'){const b=unionB(bs.map(o=>o.b));bs.forEach(o=>mv(o.n,H.x+H.w/2-(b.x+b.w/2),H.y+H.h/2-(b.y+b.h/2)));return}
    if(k==='dh'||k==='dv'){if(bs.length<3)return;const ax=k==='dh'?'x':'y',dim=k==='dh'?'w':'h';bs.sort((a,b)=>a.b[ax]-b.b[ax]);const tot=bs.reduce((s,o)=>s+o.b[dim],0),span=bs[bs.length-1].b[ax]+bs[bs.length-1].b[dim]-bs[0].b[ax],gap=(span-tot)/(bs.length-1);let cur=bs[0].b[ax];bs.forEach(o=>{const d=cur-o.b[ax];k==='dh'?mv(o.n,d,0):mv(o.n,0,d);cur+=o.b[dim]+gap});return}
    bs.forEach(o=>{const b=o.b;let dx=0,dy=0;if(k==='l')dx=all.x-b.x;if(k==='r')dx=all.x+all.w-(b.x+b.w);if(k==='cx')dx=all.x+all.w/2-(b.x+b.w/2);if(k==='t')dy=all.y-b.y;if(k==='b')dy=all.y+all.h-(b.y+b.h);if(k==='cy')dy=all.y+all.h/2-(b.y+b.h/2);mv(o.n,dx,dy)})})}
/* Delete: first press takes the stitching away and leaves the art; the second removes the art */
function delSel(){const w=selWall();if(w){deleteWall(w);return}const cs=selCells();if(!cs.length)return;
  if(cs.some(o=>eff(o.sh,o.cell).stitch!=='none')){change(()=>{cs.forEach(o=>{const sh=node(o.sh.id);if(o.whole){sh.stitch='none';sh.cells.forEach(e=>delete e.stitch)}else{const e=ensureEntry(sh,cellsOf(sh)[o.cell.i]);e.stitch='none'}})});toast('Stitching removed. The art stays. Press Delete again to remove the art.');return}
  change(()=>{const whole=new Set();sel.forEach(id=>{const k=kindOf(id);if(k==='group'||k==='shape'){whole.add(id)}});whole.forEach(id=>removeNode(id));reindex();
    cs.filter(o=>!o.whole&&!whole.has(o.sh.id)).forEach(o=>{const sh=node(o.sh.id);if(!sh)return;const rs=clOp(geo(sh.d).rings,o.cell.rings,CL.ClipType.ctDifference);if(!rs.length)removeNode(sh.id);else{sh.d=ringsD(rs);sh.cells=sh.cells.filter(e=>!pointIn(o.cell.rings,e.seed[0],e.seed[1]))}});reindex();sel=[]})}
function groupSel(){const nodes=sel.map(node).filter(n=>n&&(n.type==='group'||n.type==='shape'));if(!nodes.length)return;change(()=>{const g={id:nid('g'),type:'group',name:'Group',children:[],open:true,hidden:false};const first=IDX.get(nodes[0].id);const at=first.list.indexOf(nodes[0]);const list=first.list;nodes.forEach(n=>removeNode(n.id));list.splice(Math.min(at,list.length),0,g);g.children.push(...nodes);reindex();sel=[g.id]})}
function ungroupSel(){const gs=sel.map(node).filter(n=>n&&n.type==='group');if(!gs.length)return;change(()=>{const ns=[];gs.forEach(g=>{const e=IDX.get(g.id);const i=e.list.indexOf(g);e.list.splice(i,1,...g.children);ns.push(...g.children.map(c=>c.id))});reindex();sel=ns})}
function dupSel(){const nodes=sel.map(node).filter(n=>n&&(n.type==='group'||n.type==='shape'));if(!nodes.length)return;change(()=>{const ns=[];const re=n=>{const c=JSON.parse(JSON.stringify(n));const walk=x=>{x.id=nid(x.type==='group'?'g':'p');if(x.children)x.children.forEach(walk);if(x.walls){x.walls.forEach(w=>w.id=nid('w'));x.cells.forEach(e=>e.id=nid('c'));x.seams=[]}};walk(c);return c};nodes.forEach(n=>{const e=IDX.get(n.id);const c=re(n);e.list.splice(e.list.indexOf(n)+1,0,c);ns.push(c.id)});reindex();sel=ns;xformSel(new paper.Matrix().translate(5,5))})}

/* =====================================================================
   Angle (Z): handles across a section
   fill  → ZigZag's direction line (guide): rows follow the line through
           its handles, bending between them
   satin → ZigZag's own columns (Break into Columns): the rungs across each
           column are the handles; stitches turn through them
   ===================================================================== */
function guideFor(cell,ang){const a=rad(ang||0),u=[Math.cos(a),Math.sin(a)];const bc=[cell.b.x+cell.b.w/2,cell.b.y+cell.b.h/2];const c=pointIn(cell.rings,bc[0],bc[1])?bc:cell.ip;let mn=1e9,mx=-1e9;cell.rings.forEach(r=>r.forEach(p=>{const t=(p[0]-c[0])*u[0]+(p[1]-c[1])*u[1];mn=Math.min(mn,t);mx=Math.max(mx,t)}));
  const pts=[];for(let i=0;i<4;i++){const t=mn+(mx-mn)*(0.12+0.76*i/3);pts.push([c[0]+u[0]*t,c[1]+u[1]*t])}return pts}
function guideAngle(g){const a=g[0],b=g[g.length-1];return((deg(Math.atan2(b[1]-a[1],b[0]-a[0]))%180)+180)%180}
async function angleTarget(sh,cell){const f=eff(sh,cell);
  if(f.stitch==='fill'){zt={sh:sh.id,ci:cell.i,sig:cell.sig};if(!f.guide)change(()=>{const s=node(sh.id);const c=cellsOf(s)[cell.i];const e=ensureEntry(s,c);e.guide=guideFor(c,f.angle);sel=[e.id]});else{sel=[f.e.id];panels();draw()}return}
  if(f.stitch==='satin'){zt={sh:sh.id,ci:cell.i,sig:cell.sig};if(f.cols){sel=[f.e.id];panels();draw();return}
    toast('ZigZag is working out this satin’s columns…');let cols=[];try{cols=await satinColumnsFor(sh,cell)}catch(e){toast('ZigZag couldn’t make columns here: '+e.message);return}
    if(!cols.length){toast('ZigZag couldn’t make satin columns here (see the red circles)');return}
    change(()=>{const s=node(sh.id);const c=cellsOf(s).find(c=>c.sig===cell.sig)||cellsOf(s)[cell.i];const e=ensureEntry(s,c);e.cols=cols;e.colsSig=c.sig;sel=[e.id]});toast(`Satin handles placed on ${cols.length} column${cols.length>1?'s':''}. Drag the dots.`);return}
  toast(`Angle handles are for fill and satin. This section is ${STITCH_N[f.stitch]}.`)}
function ztCell(){if(!zt)return null;const sh=node(zt.sh);if(!sh)return null;const cs=cellsOf(sh);const c=cs.find(c=>c.sig===zt.sig)||cs[zt.ci];return c?{sh,cell:c,f:eff(sh,c)}:null}
function railPoint(rail,p){return nearestOnPl(rail,p).p}
/* Auto-split: where ZigZag cuts a satin into its columns, inside the shape */
function autoSplitLines(sh,cell){const info=ENG.satin&&ENG.satin[sh.id+'#'+cell.i];if(!info)return[];const out=[];const inside=p=>pointIn(cell.rings,p[0],p[1])&&!nearLine(cell.rings,p[0],p[1],0.3);
  info.columns.forEach(c=>{if(c.closed)return;[[c.a[0],c.b[0]],[c.a[c.a.length-1],c.b[c.b.length-1]]].forEach(([a,b])=>{if(dist(a,b)<0.3)return;const ok=[0.3,0.5,0.7].every(t=>inside([a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t]));if(!ok)return;if(out.some(l=>dist(l.a,a)+dist(l.b,b)<0.6||dist(l.a,b)+dist(l.b,a)<0.6))return;
    // reach the outline at both ends so the wall really separates
    const L=dist(a,b),u=[(b[0]-a[0])/L,(b[1]-a[1])/L];const it=geo(cell.d).item;const ext=(p,s)=>{const q=it.getNearestPoint(new paper.Point(p[0],p[1]));return q&&q.getDistance(new paper.Point(p[0],p[1]))<1.2?[q.x,q.y]:[p[0]+u[0]*s*0.05,p[1]+u[1]*s*0.05]};out.push({a:ext(a,-1),b:ext(b,1)})})});return out}
function autoSplit(sh,cell){const ls=autoSplitLines(sh,cell);if(!ls.length){toast('ZigZag sews this as one column already: nothing to split');return}
  change(()=>{const s=node(sh.id);ls.forEach(l=>s.walls.push({id:nid('w'),a:l.a,b:l.b}));reindex();sel=[s.id]});toast(`Auto-split: ${ls.length} wall${ls.length>1?'s':''} added where ZigZag cuts the columns. Hover one to change or delete it.`)}

/* did ZigZag bend the rows? It keeps them straight when the bend is too sharp
   for how far the shape reaches from the line: plan the section both ways and compare */
function guideKey(sh,cell){const f=eff(sh,cell);return f.guide?sh.id+cell.sig+JSON.stringify(f.guide)+doc.fabric:null}
function guideBent(g){if(!g||g.length<3)return false;const a=g[0],b=g[g.length-1];return g.some(p=>segDist(a,b,p)>0.3)}
async function checkGuide(){const z=ztCell();if(!z||z.f.stitch!=='fill'||!guideBent(z.f.guide))return;const key=guideKey(z.sh,z.cell);if(ENG.gchk&&ENG.gchk.key===key)return;
  try{const{svg}=docToSVG({only:[{sh:z.sh,cell:z.cell}],quick:true});const ang=guideAngle(z.f.guide);const flat=svg.replace(/ guide=[^ "]+/,' a='+ang.toFixed(3));
    const[a,b]=await Promise.all([call('plan_json',svg,doc.fabric),call('plan_json',flat,doc.fabric)]);const A=JSON.parse(a),B=JSON.parse(b);
    const same=A.stitches===B.stitches&&JSON.stringify(A.blocks[0]?.runs[0]?.pts.slice(0,80))===JSON.stringify(B.blocks[0]?.runs[0]?.pts.slice(0,80));ENG.gchk={key,ignored:same};panels();draw()}catch(e){}}
function guideIgnored(sh,cell){const k=guideKey(sh,cell);return!!(k&&ENG.gchk&&ENG.gchk.key===k&&ENG.gchk.ignored)}

/* a handle only goes as far as ZigZag can sew: test the bend, and if ZigZag
   would keep the rows straight, settle the handle back to the biggest bend that works */
async function bendSews(sh,cell,guide){const{svg}=docToSVG({only:[{sh,cell}],quick:true});if(!/ guide=/.test(svg))return true;const withG=svg.replace(/ guide=[^ "]+/,' '+guideTok(guide));if(!guideBent(guide))return true;
  const flat=svg.replace(/ guide=[^ "]+/,' a='+guideAngle(guide).toFixed(3));const[a,b]=await Promise.all([call('plan_json',withG,doc.fabric),call('plan_json',flat,doc.fabric)]);const A=JSON.parse(a),B=JSON.parse(b);
  return!(A.stitches===B.stitches&&JSON.stringify(A.blocks[0]?.runs[0]?.pts.slice(0,80))===JSON.stringify(B.blocks[0]?.runs[0]?.pts.slice(0,80)))}
async function fitGuide(eid,i,from,to){const e=node(eid);if(!e||!e.guide)return;const sh=parentOf(eid);const cell=cellOfEntry(sh,e);if(!cell)return;
  const at=t=>{const g=e.guide.map(p=>p.slice());g[i]=[from[0]+(to[0]-from[0])*t,from[1]+(to[1]-from[1])*t];return g};
  ENG.fitting=true;engPill();let best=0;
  try{if(await bendSews(sh,cell,at(1)))best=1;else{let lo=0,hi=1;for(let k=0;k<6;k++){const mid=(lo+hi)/2;if(await bendSews(sh,cell,at(mid)))lo=mid;else hi=mid}best=lo}}catch(err){best=1}
  ENG.fitting=false;const g=at(best);change(()=>{const ee=node(eid);if(ee)ee.guide=g});if(best<1)toast('That’s as far as ZigZag can bend this shape: the handle settled at the biggest bend that sews')}
