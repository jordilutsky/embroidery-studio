
/* =====================================================================
   ZigZag engine bridge
   ===================================================================== */
const ENG={worker:null,mod:null,seq:1,wait:new Map(),ready:null,version:'',plan:null,satin:null,map:null,lastSVG:'',busy:false,dirty:false,err:null};
function engStart(){
  ENG.ready=new Promise((res,rej)=>{
    let w=null;try{w=new Worker(new URL('engine/worker.js',location.href),{type:'module'})}catch(e){w=null}
    const direct=async()=>{try{const m=await import(new URL('engine/zigzag_web.js',location.href).href);await m.default();ENG.mod=m;ENG.version=m.engine_version();res()}catch(e){rej(e)}};
    if(!w){direct();return}
    const t=setTimeout(()=>{w.terminate();ENG.worker=null;direct()},20000);
    w.onmessage=e=>{const{id,ok,r,err}=e.data;if(id===0){clearTimeout(t);if(ok){ENG.worker=w;ENG.version=r;res()}else{w.terminate();direct()}return}const p=ENG.wait.get(id);if(!p)return;ENG.wait.delete(id);ok?p.res(r):p.rej(new Error(err))};
    w.onerror=()=>{clearTimeout(t);if(!ENG.worker){w.terminate();direct()}};
  });
  return ENG.ready}
async function call(fn,...args){await ENG.ready;if(ENG.worker)return new Promise((res,rej)=>{const id=ENG.seq++;ENG.wait.set(id,{res,rej});ENG.worker.postMessage({id,fn,args})});return ENG.mod[fn](...args)}

/* ---- the design as ZigZag reads it: an SVG in mm, settings in each id ---- */
const SD=new Map();
function shiftD(d){let s=SD.get(d);if(s)return s;const it=mkItem(d);it.translate(new paper.Point(O,O));s=itemD(it);if(SD.size>900)SD.clear();SD.set(d,s);return s}
const fx=v=>+v.toFixed(3);
function guideTok(g){return'guide='+g.map(p=>fx(p[0]+O)+':'+fx(p[1]+O)).join('+')}
function colsD(cols){return cols.map(c=>{const rail=r=>'M'+r.map(p=>fx(p[0]+O)+' '+fx(p[1]+O)).join(' L');const rung=r=>{const a=[r[0],r[1]],b=[r[2],r[3]];const dx=b[0]-a[0],dy=b[1]-a[1],k=0.18;return`M${fx(a[0]-dx*k+O)} ${fx(a[1]-dy*k+O)} L${fx(b[0]+dx*k+O)} ${fx(b[1]+dy*k+O)}`};return rail(c.a)+' '+rail(c.b)+' '+c.rungs.map(rung).join(' ')})}
/* opts: {only:[{sh,cell}], plain:true (no columns), quick} */
function docToSVG(opts={}){
  const ss=shapes(false);const parts=[];const map={};let n=0;let first=null;
  const only=opts.only?new Set(opts.only.map(o=>o.sh.id+'#'+o.cell.i)):null;
  const cutters=ss.map((sh,i)=>ss.slice(i+1).filter(q=>q.cut&&!q.line));
  ss.forEach((sh,si)=>{cellsOf(sh).forEach(cell=>{
    if(only&&!only.has(sh.id+'#'+cell.i))return;
    const f=eff(sh,cell);if(f.stitch==='none')return;
    if(!first)first=f.color;const color=(opts.quick??doc.quick)?first:f.color;
    const k='k'+(n++);map[k]={sh:sh.id,ci:cell.i};
    if(sh.line){parts.push(`<path id="${k} run" d="${shiftD(cell.d)}" fill="none" stroke="${color}" stroke-width="0.35"/>`);return}
    let d=null;const cut=cutters[si].filter(q=>overlap(geo(q.d).b,cell.b));
    if(cut.length&&!only){const rs=clOp(cell.rings,offsetR(cut.flatMap(q=>geo(q.d).rings),-0.5),CL.ClipType.ctDifference);if(!rs.length){delete map[k];return}d=ringsD(rs,O,O)}
    else d=shiftD(cell.d);
    const t=[k,f.stitch];
    if(f.stitch==='satin'){if(f.lean)t.push('lean='+fx(f.lean))}
    else if(f.angle!=null)t.push('a='+fx(f.angle));
    if(f.stitch==='fill'&&f.guide&&f.guide.length>1)t.push(guideTok(f.guide));
    if(f.stitch==='satin'&&f.cols&&!opts.plain&&!cut.length){colsD(f.cols).forEach((cd,ci)=>{const kk=ci?'k'+(n++):k;map[kk]={sh:sh.id,ci:cell.i};parts.push(`<path id="${kk} satin rails=1+2${f.lean?' lean='+fx(f.lean):''}" d="${cd}" fill="none" stroke="${color}" stroke-width="0.2"/>`)});return}
    parts.push(`<path id="${t.join(' ')}" d="${d}" fill="${color}" fill-rule="evenodd"/>`)})});
  const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="2000mm" height="2000mm" viewBox="0 0 2000 2000" data-zigzag="fabric=${doc.fabric} overlaps=${doc.overlaps?1:0}">\n${parts.join('\n')}\n</svg>`;
  return{svg,map,count:n}}
const firstTok=id=>String(id||'').split(/[\s_]/)[0];
function parsePlan(j,map){const dx=j.offset[0]-O,dy=j.offset[1]-O;const runs=[];let total=0;const blocks=[];let mnx=1e9,mny=1e9,mxx=-1e9,mxy=-1e9;
  const keyOf=i=>{const m=map[firstTok(j.ids[i])];return m?m.sh+'#'+m.ci:null};
  j.blocks.forEach((b,bi)=>{let cnt=0;b.runs.forEach(r=>{const n=r.pts.length/2;const pts=new Float32Array(r.pts.length);for(let i=0;i<r.pts.length;i+=2){const x=r.pts[i]+dx,y=r.pts[i+1]+dy;pts[i]=x;pts[i+1]=y;if(x<mnx)mnx=x;if(x>mxx)mxx=x;if(y<mny)mny=y;if(y>mxy)mxy=y}
    runs.push({bi,color:b.color,trim:r.trim,pts,n,start:total,own:(r.own||[]).map(([s,i])=>[s,keyOf(i)])});total+=n;cnt+=n});blocks.push({color:b.color,stitches:cnt})});
  const notes={};(j.notes||[]).forEach(([i,m])=>{const k=keyOf(i);if(!k)return;(notes[k]=notes[k]||[]).push(m)});
  const covered={};(j.covered||[]).forEach((c,i)=>{if(c){const k=keyOf(i);if(k)covered[k]=true}});
  return{runs,total,blocks,notes,covered,stitches:j.stitches,trims:j.trims,stops:j.stops,bounds:total?{x:mnx,y:mny,w:mxx-mnx,h:mxy-mny}:null}}
function parseSatin(j,map){const dx=j.offset[0]-O,dy=j.offset[1]-O;const out={};const pl=a=>{const r=[];for(let i=0;i<a.length;i+=2)r.push([a[i]+dx,a[i+1]+dy]);return r};
  (j.shapes||[]).forEach(s=>{const m=map[firstTok(s.id)];if(!m)return;const k=m.sh+'#'+m.ci;const o=out[k]=out[k]||{columns:[],problems:[]};
    s.columns.forEach(c=>o.columns.push({a:pl(c.a),b:pl(c.b),closed:c.closed}));s.problems.forEach(p=>o.problems.push({why:p.why,rings:p.rings.map(pl)}))});return out}
let rpT=0;
function replan(){clearTimeout(rpT);rpT=setTimeout(runPlan,220)}
async function runPlan(){if(!doc)return;if(ENG.busy){ENG.dirty=true;return}
  const{svg,map}=docToSVG();if(svg===ENG.lastSVG&&!ENG.err){engPill();return}
  ENG.busy=true;engPill();
  try{const anySatin=/ satin/.test(svg);const[pj,sj]=await Promise.all([call('plan_json',svg,doc.fabric),anySatin?call('satin_json',svg,doc.fabric):Promise.resolve('{"offset":[0,0],"shapes":[]}')]);
    ENG.plan=parsePlan(JSON.parse(pj),map);ENG.satin=parseSatin(JSON.parse(sj),map);ENG.map=map;ENG.lastSVG=svg;ENG.err=null;
    if(playIdx>ENG.plan.total)playIdx=-1}
  catch(e){ENG.err=String(e.message||e);console.error(e)}
  ENG.busy=false;
  if(ENG.dirty){ENG.dirty=false;ENG.busy=false;runPlan();return}
  engPill();panels();draw();checkGuide()}
function stale(){return!ENG.plan||ENG.busy||ENG.dirty}
function engPill(){const p=$('#eng');if(ENG.err){p.className='engpill bad';p.innerHTML='<i></i>ZigZag couldn’t plan this: '+esc(ENG.err.slice(0,120));p.hidden=false;return}
  if(ENG.fitting){p.className='engpill';p.innerHTML='<i></i>Fitting the bend to what ZigZag can sew…';p.hidden=false;return}
  if(ENG.busy||!ENG.plan){p.className='engpill';p.innerHTML='<i></i>'+(ENG.version?'ZigZag is working out the stitches…':'Starting ZigZag’s stitch engine…');p.hidden=false;return}p.hidden=true}
const getPlan=()=>ENG.plan||{runs:[],total:0,blocks:[],notes:{},covered:{},stitches:0,trims:0,stops:0,bounds:null};
function minutes(P){return P.stitches/(doc.spm||600)+P.stops*0.5+P.trims*0.05}

/* ---- ZigZag's Break into Columns, for one satin section ---- */
function parseColumns(svgText,key){const host=document.createElement('div');host.style.cssText='position:absolute;left:-30000px;top:0;visibility:hidden';
  const p=new DOMParser().parseFromString(svgText,'image/svg+xml');const svg0=p.querySelector('svg');svg0.setAttribute('width','2000');svg0.setAttribute('height','2000');host.appendChild(document.importNode(svg0,true));document.body.appendChild(host);
  const svg=host.querySelector('svg');const g=[...svg.querySelectorAll('g')].find(x=>firstTok(x.id)===key&&/columns/.test(x.id));const cols=[];
  if(g)[...g.querySelectorAll('path')].forEach(el=>{const it=new paper.CompoundPath({pathData:el.getAttribute('d'),insert:false});const m=el.getCTM();if(m)it.transform(new paper.Matrix(m.a,m.b,m.c,m.d,m.e,m.f));it.translate(new paper.Point(-O,-O));
    const subs=contours(it);if(subs.length<3)return;const fl=pth=>{const c=pth.clone({insert:false});c.flatten(0.03);return c.segments.map(s=>[s.point.x,s.point.y])};
    const a=fl(subs[0]),b=fl(subs[1]);const closed=dist(a[0],a[a.length-1])<0.05;
    let rungs=subs.slice(2).map(r=>{const q=r.segments.map(s=>[s.point.x,s.point.y]);const pa=nearestOnPl(a,q[0]).p,pb=nearestOnPl(b,q[q.length-1]).p;return[pa[0],pa[1],pb[0],pb[1]]});
    const len=plLen(a);const N=closed?Math.max(4,Math.min(8,Math.round(len/22))):Math.max(2,Math.min(6,Math.round(len/14)+1));
    if(rungs.length>N){const pick=[];for(let i=0;i<N;i++){const k=closed?Math.round(i*rungs.length/N):Math.round(i*(rungs.length-1)/(N-1));pick.push(rungs[Math.min(k,rungs.length-1)])}rungs=pick}
    cols.push({a,b,closed,rungs})});
  host.remove();return cols}
function plLen(pl){let L=0;for(let i=1;i<pl.length;i++)L+=dist(pl[i-1],pl[i]);return L}
function nearestOnPl(pl,p){let best=null;let at=0,acc=0;for(let i=1;i<pl.length;i++){const q=projSeg(pl[i-1],pl[i],p);const d=dist(q,p);if(!best||d<best.d){best={p:q,d,i};at=acc+dist(pl[i-1],q)}acc+=dist(pl[i-1],pl[i])}return best?{p:best.p,d:best.d,s:at}:{p,d:0,s:0}}
async function satinColumnsFor(sh,cell){const{svg,map}=docToSVG({only:[{sh,cell}],plain:true,quick:false});const key=Object.keys(map)[0];if(!key)return[];const full=(svg.match(new RegExp('id="('+key+' [^"]*)"'))||[])[1]||key+' satin';const out=await call('columns_svg',svg,doc.fabric,full);return parseColumns(out,key)}
