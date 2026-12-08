
/* =====================================================================
   panels
   ===================================================================== */
let lockAR=true;
const fmt=mm=>{const U=UNITS[doc.units];return(+(mm/U.mm).toFixed(U.dp)).toString()};
const fabName=id=>(FABRICS.find(f=>f[0]===id)||FABRICS[0])[1].split(' (')[0];
function topbar(){const b=selB();['wIn','hIn','xIn','yIn'].forEach(id=>{$('#'+id).disabled=!b||!wholeShapes().length});const H0=hoopRect();if(b&&document.activeElement?.tagName!=='INPUT'){$('#wIn').value=fmt(b.w);$('#hIn').value=fmt(b.h);$('#xIn').value=fmt(b.x-H0.x);$('#yIn').value=fmt(b.y-H0.y)}else if(!b)['wIn','hIn','xIn','yIn'].forEach(id=>$('#'+id).value='');
  $$('.units button').forEach(x=>x.classList.toggle('on',x.dataset.u===doc.units));$('#lockB').classList.toggle('on',lockAR);
  $('#undoB').disabled=!hist.length;$('#redoB').disabled=!redoS.length;$('#proj').textContent=doc.name;
  const cs=selCells().filter(o=>!o.whole);$('#joinB').disabled=!(cs.length>1||selShapes().length>1);
  $('#pathB').disabled=wholeShapes().length<2;
  const P=getPlan();const H=hoopRect();const db=P.bounds;const big=db&&(db.w>H.w+.01||db.h>H.h+.01);$('#hoopChip').classList.toggle('bad',!!big);$('#hoopChip').textContent=H.n+' · '+fabName(doc.fabric)+(big?' · too big':'');
  $('#thrSw').style.setProperty('--c',doc.thread);$('#qsIn').checked=!!doc.quick;$$('.views button').forEach(x=>x.classList.toggle('on',x.dataset.v===vmode))}
function stats(){const P=getPlan();const m=minutes(P);$('#stats').innerHTML=ENG.plan?`<b>${P.stitches.toLocaleString()}</b> stitches · ${P.stops} stop${P.stops===1?'':'s'} · ${P.trims} trims · ≈ <b>${m<1?'<1':Math.round(m)} min</b>`:'Working out stitches…'}
const ICON={fill:'<path d="M4 8l4-4M4 14 14 4M4 20 20 4M10 20l10-10M16 20l4-4"/>',satin:'<path d="M6 3l12 2M6 7l12 2M6 11l12 2M6 15l12 2M6 19l12 2"/>',run:'<path d="M3 16h3M9 13h3M15 10h3M20 8h1"/>',contour:'<rect x="4" y="4" width="16" height="16" rx="4"/><rect x="8" y="8" width="8" height="8" rx="2"/>',ripple:'<path d="M12 4a8 8 0 1 0 8 8"/><path d="M12 8a4 4 0 1 0 4 4"/>',meander:'<path d="M4 16c3-8 5 4 8-4s5 4 8-4"/>',blanket:'<path d="M3 18h18M6 18v-7M11 18v-7M16 18v-7"/>',cross:'<path d="m5 5 5 5M10 5 5 10M14 14l5 5M19 14l-5 5M14 5l5 5M19 5l-5 5M5 14l5 5M10 14l-5 5"/>',none:'<circle cx="12" cy="12" r="8"/><path d="m6.5 17.5 11-11"/>'};
const ico=k=>`<svg class="i" viewBox="0 0 24 24">${ICON[k]}</svg>`;
function issuesFor(cs){const out=[];cs.forEach(o=>{const k=o.sh.id+'#'+o.cell.i;const s=ENG.satin&&ENG.satin[k];if(s)s.problems.forEach(p=>out.push(p.why));const n=getPlan().notes[k];if(n)n.forEach(m=>{if(!out.includes(m))out.push(m)})});return[...new Set(out)]}
function stitchPanel(){const el=$('#stitchP');const w=selWall();
  if(w){const isSeam=kindOf(w)==='seam';el.innerHTML=`<h3>${isSeam?'Slice':'Wall'} <small>${esc(parentOf(w).name)}</small></h3><p class="muted" style="margin:0 0 10px">${isSeam?'This cut made a separate piece. Switch it to a wall to put the pieces back as one shape with a wall here.':'A wall splits the shape into sections that each get their own stitch. Switch it to a slice to make the cut-off part its own piece.'}</p><div class="prop"><span>Type</span><div class="seg" id="wkSeg"><button data-wk="wall" class="${isSeam?'':'on'}">Wall</button><button data-wk="slice" class="${isSeam?'on':''}">Slice</button></div></div><div class="prop"><span></span><button class="sbtn" id="wkDel">Delete (the shape heals)</button></div>`;return}
  const cs=selCells();
  if(!cs.length){el.innerHTML=`<h3>Stitch <small>nothing selected</small></h3><p class="muted" style="margin:0">Click a shape to set its stitch. Fill (K) fills any pocket you click with the thread at the bottom of the tools.</p>`;return}
  const F=cs.map(o=>eff(o.sh,o.cell));const one=k=>{const v=new Set(F.map(f=>f[k]));return v.size===1?[...v][0]:undefined};
  const st=one('stitch'),col=one('color');const ss=selShapes();const s1=ss.length===1?ss[0]:null;const whole=cs.every(o=>o.whole);
  const nm=s1?s1.name+(whole?'':` · ${cs.length} section${cs.length>1?'s':''}`):`${ss.length} shapes`;
  const iss=issuesFor(cs);const splitable=cs.filter(o=>F[cs.indexOf(o)].stitch==='satin').map(o=>({o,n:autoSplitLines(o.sh,o.cell).length})).filter(x=>x.n);
  let h=`<h3>${esc(nm)} <small>${s1&&!s1.line?cellsOf(s1).length+' section'+(cellsOf(s1).length>1?'s':''):''}</small></h3>
  <div class="stypes">${(s1&&s1.line?[['run','Run'],['none','None']]:STITCH).map(([k,n])=>`<button data-st="${k}" class="${st===k?'on':''}" title="${n}">${ico(k)}${n}</button>`).join('')}</div>`;
  if(iss.length)h+=`<div class="issue"><b>ZigZag can’t sew satin everywhere here.</b> Circled in red on the canvas.<ul style="margin:6px 0 0;padding-left:18px">${iss.slice(0,4).map(m=>`<li>${esc(m)}</li>`).join('')}</ul></div>`;
  if(splitable.length){const n=splitable.reduce((a,x)=>a+x.n,0);h+=`<div class="prop"><span>Auto-split</span><button class="sbtn" id="autoSplitB">Make the ${n} pink line${n>1?'s':''} walls</button></div><p class="muted" style="margin:-4px 0 6px">Pink dashed lines are where ZigZag cuts this satin into columns.</p>`}
  h+=`<div class="prop"><span>Thread</span><button class="tsw" id="secThr">${col?`<i style="--c:${col}"></i><span>${esc(tname(col))}</span>`:'<i style="--c:linear-gradient(90deg,#ccc,#888)"></i><span>Mixed</span>'}</button></div>`;
  if(st==='fill'||st==='contour'||st==='cross'){const f=F[0];const g=cs.length===1&&f.guide;const a=g?Math.round(guideAngle(f.guide)):(one('angle')!=null?Math.round(one('angle')):'');
    h+=`<div class="prop"><span>Direction</span><span class="val">${a===''?'<span class="muted">ZigZag’s</span>':''}</span></div><div class="rangeRow"><input type="range" id="angR" min="0" max="179" value="${a===''?0:a}"><input type="number" id="angN" min="0" max="179" value="${a}">°</div>
    ${g&&guideIgnored(cs[0].sh,cs[0].cell)?`<div class="issue"><b>ZigZag kept these rows straight.</b> The bend is too sharp for how far this shape reaches from the handles. Drag the orange handles into a gentler curve.</div>`:''}<p class="muted" style="margin:6px 0">${g?`${f.guide.length} handles across it: drag them with Angle (Z) to bend the rows. <button class="ghost" id="straightB">Straighten</button>`:'Angle (Z) puts handles across it to bend the rows.'}</p>`}
  if(st==='satin'){const ln=one('lean');const f=F[0];h+=`<div class="prop"><span>Lean</span><span class="val muted">from square across</span></div><div class="rangeRow"><input type="range" id="leanR" min="-60" max="60" value="${ln||0}"><input type="number" id="leanN" min="-60" max="60" value="${ln||0}">°</div>
    <p class="muted" style="margin:6px 0">${cs.length===1&&f.cols?`Handles on ${f.cols.length} column${f.cols.length>1?'s':''}: drag them with Angle (Z). <button class="ghost" id="colsReset">Back to ZigZag’s</button>`:'Angle (Z) puts handles on its columns to turn the stitches.'}</p>`}
  if(s1&&!s1.line){h+=`<div class="prop"><span>Cut into the layer below</span><label class="switch"><input type="checkbox" id="cutIn" ${s1.cut?'checked':''}><i></i></label></div><p class="muted" style="margin:-4px 0 6px">${s1.cut?'The art below gets a hole where this sits (0.5 mm overlap kept). It moves with this piece.':'Sewn on top. ZigZag still leaves out stitches hidden under it.'}</p>
    <div class="prop"><span>This is a border</span><label class="switch"><input type="checkbox" id="bordIn" ${s1.border?'checked':''}><i></i></label></div>
    ${s1.border?`<div class="prop"><span>Width</span><span class="val"><input type="number" id="bordW" step="0.25" min="-3" max="6" value="${s1.border.delta}"> mm</span></div><p class="muted" style="margin:-4px 0 6px">Grows or shrinks the ring evenly, like Cricut’s offset.</p>`:''}`}
  const parts=cs.filter(o=>!o.whole);if(parts.length>1)h+=`<div class="prop"><span>Sections</span><button class="sbtn" id="joinHere">Join</button></div>`;
  el.innerHTML=h}
function setOnCells(key,val,extra){change(()=>{const cs=selCells();const done=new Set();cs.forEach(o=>{const sh=node(o.sh.id);if(o.whole){if(done.has(sh.id))return;done.add(sh.id);sh[key]=val;sh.cells.forEach(e=>{delete e[key];if(extra)extra(e,sh,true)})}else{const e=ensureEntry(sh,cellsOf(sh)[o.cell.i]);e[key]=val;if(extra)extra(e,sh,false)}})})}
function layersPanel(){const ul=$('#layers');const rows=[];const selSet=new Set(sel);
  const summary=sh=>{const cs=cellsOf(sh);const st=new Set(cs.map(c=>eff(sh,c).stitch));return(st.size===1?STITCH_N[[...st][0]]:'Mixed')+(cs.length>1?` · ${cs.length} sections`:'')+(sh.walls.length?` · ${sh.walls.length} wall${sh.walls.length>1?'s':''}`:'')+(sh.cut?' · cuts below':'')+(sh.border?' · border':'')};
  const walk=(list,depth)=>{for(let i=list.length-1;i>=0;i--){const n=list[i];const pad=8+depth*14;
    if(n.type==='group'){rows.push(`<li class="lrow ${selSet.has(n.id)?'on':''} ${n.hidden?'off':''}" draggable="true" data-id="${n.id}" style="padding-left:${pad}px"><button class="caret ${n.open?'open':''}" data-tog="${n.id}" aria-label="Open group"><svg viewBox="0 0 12 12"><path d="M4 2l4 4-4 4"/></svg></button><span class="fold"><svg class="i" viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg></span><span class="nm"><b data-ren="${n.id}">${esc(n.name)}</b><small>${n.children.length} item${n.children.length>1?'s':''}</small></span><button class="ibtn" data-eye="${n.id}" aria-label="Show or hide">${eye(n.hidden)}</button></li>`);if(n.open)walk(n.children,depth+1);continue}
    const cs=cellsOf(n);const cols=[...new Set(cs.map(c=>eff(n,c).color))];const multi=cs.length>1;
    rows.push(`<li class="lrow ${selSet.has(n.id)?'on':''} ${n.hidden?'off':''}" draggable="true" data-id="${n.id}" style="padding-left:${pad}px"><button class="caret ${n.open?'open':''} ${multi?'':'none'}" data-tog="${n.id}" aria-label="Show sections"><svg viewBox="0 0 12 12"><path d="M4 2l4 4-4 4"/></svg></button><span class="sw" style="--c:${cols.length>1?`conic-gradient(${cols.join(',')})`:cols[0]||n.color}"></span><span class="nm"><b data-ren="${n.id}">${esc(n.name)}</b><small>${summary(n)}</small></span><button class="ibtn" data-eye="${n.id}" aria-label="Show or hide">${eye(n.hidden)}</button></li>`);
    if(multi&&n.open)for(let j=cs.length-1;j>=0;j--){const c=cs[j];const f=eff(n,c);const on=f.e&&selSet.has(f.e.id);rows.push(`<li class="lrow ${on?'on':''}" data-cell="${n.id}#${j}" style="padding-left:${pad+34}px"><span class="dot" style="--c:${f.color}"></span><span class="nm"><b style="font-weight:500">Section ${j+1}</b></span><span class="badge">${STITCH_N[f.stitch]}</span></li>`)}}};
  walk(doc.children,0);ul.innerHTML=rows.join('')||'<li class="muted" style="padding:10px">Import an SVG or draw a shape to start.</li>';$('#lcount').textContent=`${shapes(true).length} layers · top sews last`}
const eye=h=>h?'<svg class="i" viewBox="0 0 24 24"><path d="M3 3l18 18"/><path d="M10.6 6.1A10 10 0 0 1 12 6c5 0 9 6 9 6a17 17 0 0 1-3 3.5M6.6 6.6A17 17 0 0 0 3 12s4 6 9 6a9 9 0 0 0 4.4-1.1"/></svg>':'<svg class="i" viewBox="0 0 24 24"><path d="M3 12s4-6 9-6 9 6 9 6-4 6-9 6-9-6-9-6z"/><circle cx="12" cy="12" r="2.5"/></svg>';
function panels(){reindex();topbar();stitchPanel();layersPanel();stats();hint()}

/* panel events */
$('#stitchP').addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;
  if(b.dataset.st){const k=b.dataset.st;setOnCells('stitch',k);return}
  if(b.dataset.wk){const w=selWall();if(!w)return;const isSeam=kindOf(w)==='seam';if(b.dataset.wk==='slice'&&!isSeam)wallToSlice(w);if(b.dataset.wk==='wall'&&isSeam)mergeSeam(w,true);return}
  if(b.id==='wkDel'){const w=selWall();if(w)deleteWall(w);return}
  if(b.id==='secThr'){openThr(b,'sel');return}
  if(b.id==='straightB'){setOnCells('angle',Math.round(guideAngle(selCells()[0]&&eff(selCells()[0].sh,selCells()[0].cell).guide||[[0,0],[1,0]])),e2=>{delete e2.guide});return}
  if(b.id==='colsReset'){change(()=>selCells().forEach(o=>{const f=eff(o.sh,o.cell);if(f.e){delete f.e.cols;delete f.e.colsSig}}));return}
  if(b.id==='autoSplitB'){const cs=selCells().filter(o=>eff(o.sh,o.cell).stitch==='satin');const all=cs.map(o=>({sh:o.sh,ls:autoSplitLines(o.sh,o.cell)})).filter(x=>x.ls.length);if(!all.length)return;change(()=>{all.forEach(x=>{const s=node(x.sh.id);x.ls.forEach(l=>s.walls.push({id:nid('w'),a:l.a,b:l.b}))})});toast('Auto-split: walls added where ZigZag cuts the columns. Hover one to change or delete it.');return}
  if(b.id==='joinHere'){joinSel();return}});
function setAngle(v){v=((Math.round(+v)%180)+180)%180;const cs=selCells();
  // with handles, turning the angle turns the handles with it
  const g=cs.length===1&&eff(cs[0].sh,cs[0].cell).guide;if(g){change(()=>{const e=eff(node(cs[0].sh.id),cs[0].cell).e;const old=guideAngle(e.guide);const d=rad(v-old);const c=e.guide.reduce((a,p)=>[a[0]+p[0]/e.guide.length,a[1]+p[1]/e.guide.length],[0,0]);e.guide=e.guide.map(p=>[c[0]+(p[0]-c[0])*Math.cos(d)-(p[1]-c[1])*Math.sin(d),c[1]+(p[0]-c[0])*Math.sin(d)+(p[1]-c[1])*Math.cos(d)])});return}
  setOnCells('angle',v,(e,sh,whole)=>{if(whole)delete e.guide})}
$('#stitchP').addEventListener('input',e=>{const t=e.target;if(t.id==='angR')$('#angN').value=t.value;if(t.id==='leanR')$('#leanN').value=t.value});
$('#stitchP').addEventListener('change',e=>{const t=e.target;
  if(t.id==='angR'||t.id==='angN'){if(t.value==='')setOnCells('angle',null);else setAngle(t.value);return}
  if(t.id==='leanR'||t.id==='leanN'){const v=Math.max(-60,Math.min(60,+t.value||0));setOnCells('lean',v||null);return}
  if(t.id==='cutIn'){const sh=selShapes()[0];change(()=>{node(sh.id).cut=t.checked});return}
  if(t.id==='bordIn'){const sh=selShapes()[0];if(!sh)return;if(t.checked){if(isRingRs(geo(sh.d).rings))change(()=>{node(sh.id).border={base:sh.d,delta:0}});else makeBorder(sh)}else change(()=>{node(sh.id).border=null});return}
  if(t.id==='bordW'){const sh=selShapes()[0];if(!sh||!sh.border)return;const v=Math.max(-3,Math.min(6,+t.value||0));change(()=>setBorderDelta(node(sh.id),v));return}});
$('#wallChip').addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;const w=selWall();if(!w)return;if(b.id==='wallDel'){deleteWall(w);return}const isSeam=kindOf(w)==='seam';if(b.dataset.wk==='slice'&&!isSeam)wallToSlice(w);if(b.dataset.wk==='wall'&&isSeam)mergeSeam(w,true)});
/* layers */
let dragId=null;
$('#layers').addEventListener('click',e=>{const row=e.target.closest('.lrow');if(!row)return;const tog=e.target.closest('[data-tog]');if(tog){const n=node(tog.dataset.tog);if(n){n.open=!n.open;save();layersPanel()}return}
  const ey=e.target.closest('[data-eye]');if(ey){const n=node(ey.dataset.eye);change(()=>{n.hidden=!n.hidden});return}
  if(row.dataset.cell){const[sid,ci]=row.dataset.cell.split('#');const sh=node(sid);const c=cellsOf(sh)[+ci];if(c)selectCell(sh,c,e.shiftKey);if(tool!=='direct'&&tool!=='angle')setTool('direct');panels();draw();return}
  const id=row.dataset.id;if(e.shiftKey)sel=sel.includes(id)?sel.filter(x=>x!==id):[...sel,id];else sel=[id];if(['fill','hand','pen','wall','slice'].includes(tool))setTool('select');panels();draw()});
$('#layers').addEventListener('dblclick',e=>{const b=e.target.closest('[data-ren]');if(!b)return;const n=node(b.dataset.ren);const inp=document.createElement('input');inp.value=n.name;b.replaceWith(inp);inp.focus();inp.select();const done=ok=>{if(ok&&inp.value.trim()&&inp.value!==n.name)change(()=>{n.name=inp.value.trim()});else layersPanel()};inp.addEventListener('keydown',k=>{if(k.key==='Enter')done(true);if(k.key==='Escape')done(false)});inp.addEventListener('blur',()=>done(true))});
$('#layers').addEventListener('pointermove',e=>{const row=e.target.closest('.lrow');let h=null;if(row&&row.dataset.cell){const[sid,ci]=row.dataset.cell.split('#');const sh=node(sid);const c=sh&&cellsOf(sh)[+ci];if(c)h={cell:c}}else if(row&&node(row.dataset.id))h={shapes:shapesIn(node(row.dataset.id))};hover=h;draw()});
$('#layers').addEventListener('pointerleave',()=>{hover=null;draw()});
$('#layers').addEventListener('dragstart',e=>{const row=e.target.closest('.lrow');if(!row||!row.dataset.id)return;dragId=row.dataset.id;e.dataTransfer.effectAllowed='move';try{e.dataTransfer.setData('text/plain',dragId)}catch(x){}});
function dropPos(row,e){if(!row.dataset.id)return null;const r=row.getBoundingClientRect();const f=(e.clientY-r.top)/r.height;const n=node(row.dataset.id);if(!n)return null;if(n.type==='group'&&f>0.25&&f<0.75)return'into';return f<0.5?'before':'after'}
$('#layers').addEventListener('dragover',e=>{const row=e.target.closest('.lrow');$$('.lrow').forEach(r=>r.classList.remove('db','da','di'));if(!row||!dragId||row.dataset.id===dragId)return;const pos=dropPos(row,e);if(!pos)return;e.preventDefault();row.classList.add(pos==='before'?'db':pos==='after'?'da':'di')});
$('#layers').addEventListener('dragleave',e=>{if(!e.relatedTarget||!$('#layers').contains(e.relatedTarget))$$('.lrow').forEach(r=>r.classList.remove('db','da','di'))});
$('#layers').addEventListener('drop',e=>{const row=e.target.closest('.lrow');$$('.lrow').forEach(r=>r.classList.remove('db','da','di'));if(!row||!dragId)return;e.preventDefault();const pos=dropPos(row,e);const tid=row.dataset.id,did=dragId;dragId=null;if(!pos||tid===did)return;
  const dn=node(did),tn=node(tid);if(dn.type==='group'){let e2=IDX.get(tid);while(e2){if(e2.n.id===did)return;e2=e2.parent?IDX.get(e2.parent.id):null}}
  change(()=>{const de=IDX.get(did);de.list.splice(de.list.indexOf(dn),1);reindex();if(pos==='into'){tn.children.push(dn);tn.open=true}else{const te=IDX.get(tid);const i=te.list.indexOf(tn);te.list.splice(pos==='before'?i+1:i,0,dn)}reindex();sel=[did]})});
$('#layers').addEventListener('dragend',()=>{dragId=null;$$('.lrow').forEach(r=>r.classList.remove('db','da','di'))});

/* top bar */
function applySize(which){const b=selB();if(!b||!wholeShapes().length)return;const U=UNITS[doc.units];const v=parseFloat($('#'+which).value);if(!isFinite(v))return topbar();const mm=v*U.mm;const H0=hoopRect();let m;
  if(which==='wIn'||which==='hIn'){if(mm<=0.1)return topbar();let sx=which==='wIn'?mm/b.w:1,sy=which==='hIn'?mm/b.h:1;if(lockAR){if(which==='wIn')sy=sx;else sx=sy}if(Math.abs(sx-1)<1e-6&&Math.abs(sy-1)<1e-6)return;m=new paper.Matrix().translate(b.x,b.y).scale(sx,sy).translate(-b.x,-b.y)}
  else{const dx=which==='xIn'?mm-(b.x-H0.x):0,dy=which==='yIn'?mm-(b.y-H0.y):0;if(Math.abs(dx)<1e-6&&Math.abs(dy)<1e-6)return;m=new paper.Matrix().translate(dx,dy)}
  change(()=>xformSel(m))}
['wIn','hIn','xIn','yIn'].forEach(id=>{const el=$('#'+id);el.addEventListener('keydown',e=>{if(e.key==='Enter'){applySize(id);el.blur()}if(e.key==='Escape'){el.blur();topbar()}});el.addEventListener('blur',()=>setTimeout(()=>applySize(id),0))});
$('#rIn').addEventListener('keydown',e=>{if(e.key!=='Enter')return;const v=parseFloat(e.target.value);e.target.value='';const b=selB();if(!b||!isFinite(v))return;change(()=>xformSel(new paper.Matrix().rotate(v,b.x+b.w/2,b.y+b.h/2)))});
$('#flipH').onclick=()=>{const b=selB();if(b)change(()=>xformSel(new paper.Matrix().translate(b.x+b.w/2,0).scale(-1,1).translate(-(b.x+b.w/2),0)))};
$('#flipV').onclick=()=>{const b=selB();if(b)change(()=>xformSel(new paper.Matrix().translate(0,b.y+b.h/2).scale(1,-1).translate(0,-(b.y+b.h/2))))};
$('#lockB').onclick=()=>{lockAR=!lockAR;topbar()};
$$('.units button').forEach(b=>b.onclick=()=>{doc.units=b.dataset.u;save();panels();draw()});
$('#undoB').onclick=undo;$('#redoB').onclick=redo;$('#joinB').onclick=joinSel;$('#borderB').onclick=()=>makeBorder();
function menu(btn,list){btn.addEventListener('click',e=>{e.stopPropagation();const open=list.hidden;closePops();list.hidden=!open})}
menu($('#alignB'),$('#alignM'));menu($('#pathB'),$('#pathM'));menu($('#fileB'),$('#fileM'));
$('#alignM').onclick=e=>{const b=e.target.closest('[data-al]');if(b){closePops();align(b.dataset.al)}};
$('#pathM').onclick=e=>{const b=e.target.closest('[data-pf]');if(b){closePops();pathfinder(b.dataset.pf)}};
$('#fileM').onclick=e=>{const b=e.target.closest('[data-f]');if(!b)return;closePops();const f=b.dataset.f;
  if(f==='import'||f==='open')$('#file').click();if(f==='save')saveDesign();if(f==='sheet')worksheet();if(f==='dst')exportMachine('dst');if(f==='pes')exportMachine('pes');if(f==='sample'){change(()=>loadSample(true));sel=[];home();panels()}};
$('#dstB').onclick=()=>exportMachine('dst');
$$('.views button').forEach(b=>b.onclick=()=>{vmode=b.dataset.v;topbar();draw()});
$$('.tool[data-tool]').forEach(b=>b.onclick=()=>setTool(b.dataset.tool));
$('#upB').onclick=()=>$('#file').click();
$('#zIn').onclick=()=>zoomAt(1.25,vp.clientWidth/2,vp.clientHeight/2);$('#zOut').onclick=()=>zoomAt(0.8,vp.clientWidth/2,vp.clientHeight/2);$('#homeB').onclick=home;
$('#qsIn').onchange=e=>{change(()=>{doc.quick=e.target.checked});toast(doc.quick?'Quick sew: everything sews in one colour, no thread changes':'Quick sew off: thread changes are back')};
function closePops(){$$('.mlist').forEach(m=>m.hidden=true);$('#hoopPop').hidden=true;$('#thrPop').hidden=true}
document.addEventListener('pointerdown',e=>{if(!e.target.closest('.pop,.menu,#hoopChip,#thrB,#secThr'))closePops()});
/* hoop + fabric */
$('#hoopChip').onclick=e=>{e.stopPropagation();const p=$('#hoopPop');const open=p.hidden;closePops();if(!open)return;
  $('#hlist').innerHTML=HOOPS.map(h=>`<button data-h="${h.id}" class="${doc.hoop===h.id?'on':''}"><b>${h.n}</b><small>${h.w} × ${h.h} mm</small></button>`).join('');
  $('#fabSel').innerHTML=FABRICS.map(([k,n])=>`<option value="${k}" ${doc.fabric===k?'selected':''}>${esc(n)}</option>`).join('');
  $$('#orSeg button').forEach(b=>b.classList.toggle('on',b.dataset.o===doc.orient));$('#spmIn').value=doc.spm;$('#ovIn').checked=!!doc.overlaps;
  const db=getPlan().bounds;const H=hoopRect();$('#hoopFit').textContent=db?(db.w>H.w+.01||db.h>H.h+.01?`Your design is ${fmt(db.w)} × ${fmt(db.h)} ${doc.units}. It needs ${Math.ceil(db.w/H.w)*Math.ceil(db.h/H.h)} hoopings here (dashed orange boxes), or pick a bigger hoop.`:`Your design (${fmt(db.w)} × ${fmt(db.h)} ${doc.units}) fits.`):'';p.hidden=false};
$('#hlist').onclick=e=>{const b=e.target.closest('[data-h]');if(b){change(()=>{doc.hoop=b.dataset.h});$('#hoopPop').hidden=true;$('#hoopChip').click()}};
$$('#orSeg button').forEach(b=>b.onclick=()=>{change(()=>{doc.orient=b.dataset.o});$$('#orSeg button').forEach(x=>x.classList.toggle('on',x.dataset.o===doc.orient))});
$('#fabSel').onchange=e=>change(()=>{doc.fabric=e.target.value});
$('#spmIn').onchange=e=>change(()=>{doc.spm=Math.max(200,Math.min(1500,+e.target.value||600))});
$('#ovIn').onchange=e=>change(()=>{doc.overlaps=e.target.checked});
/* thread */
let thrTarget='fill';
function openThr(anchor,target){thrTarget=target;const p=$('#thrPop');const open=p.hidden;closePops();if(!open)return;const r=anchor.getBoundingClientRect(),sr=$('#stage').getBoundingClientRect();p.style.left=Math.max(8,Math.min(r.left-sr.left,sr.width-300))+'px';p.style.top=Math.max(8,Math.min(r.top-sr.top-100,sr.height-380))+'px';thrFill();p.hidden=false}
function curThr(){if(thrTarget==='sel'){const c=new Set(selCells().map(o=>eff(o.sh,o.cell).color));return c.size===1?[...c][0]:null}return doc.thread}
function thrFill(){const tabs=['Brother','Janome','My threads'];$('#chartTabs').innerHTML=tabs.map(t=>`<button data-ch="${t}" class="${doc.chart===t?'on':''}">${t}</button>`).join('');const list=chartList();const cur=curThr();const near=cur&&nearest(cur);
  $('#swg').innerHTML=list.length?list.map(t=>`<button data-c="${t[1]}" title="${esc(t[0])}${t[2]&&doc.chart==='Janome'?' '+t[2]:''}" style="--c:${t[1]}" class="${near&&near[1]===t[1]&&cur&&dE(lab(cur),lab(t[1]))<1?'on':''}"></button>`).join(''):'<p class="muted" style="grid-column:1/-1">No threads saved yet. Pick a custom colour and press “Add to My threads”.</p>';
  $('#thrName').textContent=cur?`${cur.toUpperCase()} · closest ${doc.chart==='My threads'?'saved':doc.chart} thread: ${tname(cur)}`:'Mixed colours';if(cur)$('#colIn').value=cur}
function setThr(c){if(thrTarget==='sel')setOnCells('color',c);else{doc.thread=c;save();topbar()}thrFill()}
$('#thrB').onclick=e=>{e.stopPropagation();openThr($('#thrB'),'fill')};
$('#chartTabs').onclick=e=>{const b=e.target.closest('[data-ch]');if(b){doc.chart=b.dataset.ch;save();thrFill();panels()}};
$('#swg').onclick=e=>{const b=e.target.closest('[data-c]');if(b)setThr(b.dataset.c)};
$('#colIn').onchange=e=>setThr(e.target.value);
$('#addMy').onclick=()=>{const c=curThr()||doc.thread;if(!doc.my.some(t=>t[1]===c)){doc.my.push(['My '+(doc.my.length+1),c]);save()}doc.chart='My threads';thrFill();toast('Saved to My threads')};
$('#matchAll').onclick=()=>{const list=chartList();if(!list.length)return;change(()=>shapes(true).forEach(sh=>{sh.color=nearest(sh.color,list)[1];sh.cells.forEach(e=>{if(e.color)e.color=nearest(e.color,list)[1]})}));thrFill();toast(`Every colour now matches a ${doc.chart} thread`)};
$('#groupB').onclick=groupSel;$('#ungroupB').onclick=ungroupSel;$('#dupB').onclick=dupSel;$('#delB').onclick=delSel;
/* player */
$('#playB').onclick=()=>{const P=getPlan();if(!P.total)return;if(playing){playing=false;setPlayIcon();return}if(playIdx<0||playIdx>=P.total)playIdx=0;playing=true;setPlayIcon();let last=performance.now();const rate=Math.max(400,P.total/14);
  const step=t=>{if(!playing)return;const dt=(t-last)/1000;last=t;playIdx=Math.min(P.total,playIdx+Math.max(1,Math.round(rate*dt)));$('#scrub').value=Math.round(playIdx/P.total*1000);draw();if(playIdx>=P.total){playing=false;playIdx=-1;setPlayIcon();$('#scrub').value=1000;draw();return}requestAnimationFrame(step)};requestAnimationFrame(step)};
function setPlayIcon(){$('#playI').innerHTML=playing?'<path d="M8 5v14M16 5v14"/>':'<path d="M7 5v14l11-7z"/>'}
$('#scrub').oninput=e=>{const P=getPlan();playing=false;setPlayIcon();const v=+e.target.value;playIdx=v>=1000?-1:Math.round(v/1000*P.total);draw()};

/* =====================================================================
   files: ZigZag writes the machine file
   ===================================================================== */
const dlP=window.claude&&typeof window.claude.use==='function'?window.claude.use('downloads').catch(()=>null):Promise.resolve(null);
async function offer(filename,data){const dl=await dlP;if(!dl){toast('Saving files isn’t available in this view. Open the page in claude.ai to download.');return false}try{await dl.save({filename,data});toast('Saved '+filename);return true}catch(err){if(err&&err.code==='declined')toast('Save cancelled');else if(err&&err.code==='rate_limited')toast('A save is already open. Try again in a moment.');else toast('Couldn’t save: '+(err&&err.message||'unavailable'));return false}}
const safeName=()=>(doc.name||'design').replace(/[^A-Za-z0-9 _.-]/g,'').trim()||'design';
function saveDesign(){offer(safeName()+'.stitchstudio.json',JSON.stringify({app:'Stitch Studio',v:2,doc}))}
function openDoc(o){if(!o.doc||!Array.isArray(o.doc.children))throw new Error('Not a Stitch Studio file');if((o.v||1)<2)throw new Error('This file is from prototype 1. Import the SVG again instead.');change(()=>{doc=Object.assign(newDoc(),o.doc);reindex();sel=[]})}
$('#file').onchange=async e=>{const f=e.target.files[0];e.target.value='';if(!f)return;const text=await f.text();
  try{if(/\.json$/i.test(f.name)||text.trim().startsWith('{')){openDoc(JSON.parse(text));home();toast('Opened '+f.name)}else{change(()=>importSVG(text,f.name.replace(/\.svg$/i,'')));home();toast('Imported '+f.name+' as stacked layers')}}catch(err){toast('Couldn’t open that file: '+err.message)}};
['dragenter','dragover'].forEach(t=>$('#stage').addEventListener(t,e=>{if([...e.dataTransfer.types].includes('Files')){e.preventDefault();$('#drop').hidden=false}}));
['dragleave','drop'].forEach(t=>$('#stage').addEventListener(t,e=>{if(t==='dragleave'&&$('#stage').contains(e.relatedTarget))return;$('#drop').hidden=true}));
$('#stage').addEventListener('drop',async e=>{const f=[...e.dataTransfer.files][0];if(!f)return;e.preventDefault();const text=await f.text();try{if(/\.json$/i.test(f.name))openDoc(JSON.parse(text));else change(()=>importSVG(text,f.name.replace(/\.svg$/i,'')));home();toast('Imported '+f.name)}catch(err){toast('Couldn’t open that file: '+err.message)}});
const CRC=(()=>{const t=new Uint32Array(256);for(let n=0;n<256;n++){let c=n;for(let k=0;k<8;k++)c=c&1?0xEDB88320^(c>>>1):c>>>1;t[n]=c>>>0}return t})();
function crc32(b){let c=0xFFFFFFFF;for(let i=0;i<b.length;i++)c=CRC[(c^b[i])&255]^(c>>>8);return(c^0xFFFFFFFF)>>>0}
function zip(files){const parts=[],cd=[];let off=0;const enc=new TextEncoder();const u16=v=>[v&255,(v>>8)&255],u32=v=>[v&255,(v>>8)&255,(v>>16)&255,(v>>>24)&255];
  files.forEach(f=>{const nm=enc.encode(f.name),crc=crc32(f.data),sz=f.data.length;const lh=new Uint8Array([...u32(0x04034b50),...u16(20),...u16(0),...u16(0),...u16(0),...u16(0x21),...u32(crc),...u32(sz),...u32(sz),...u16(nm.length),...u16(0)]);parts.push(lh,nm,f.data);
    cd.push(new Uint8Array([...u32(0x02014b50),...u16(20),...u16(20),...u16(0),...u16(0),...u16(0),...u16(0x21),...u32(crc),...u32(sz),...u32(sz),...u16(nm.length),...u16(0),...u16(0),...u16(0),...u16(0),...u32(0),...u32(off)]),nm);off+=lh.length+nm.length+sz});
  const cdLen=cd.reduce((a,x)=>a+x.length,0);const end=new Uint8Array([...u32(0x06054b50),...u16(0),...u16(0),...u16(files.length),...u16(files.length),...u32(cdLen),...u32(off),...u16(0)]);return new Blob([...parts,...cd,end],{type:'application/zip'})}
async function machineBytes(ext){const{svg}=docToSVG();return call('machine_file',svg,doc.fabric,ext)}
async function exportMachine(ext){const P=getPlan();if(!P.stitches){toast('Nothing to sew yet: give a shape a stitch type first');return}toast(`ZigZag is writing the ${ext.toUpperCase()}…`);
  try{const bytes=await machineBytes(ext);await offer(safeName()+(doc.quick?' quick sew':'')+' '+ext.toUpperCase()+'.zip',zip([{name:safeName()+'.'+ext,data:new Uint8Array(bytes)},{name:safeName()+' worksheet.html',data:new TextEncoder().encode(sheetHTML(true))}]))}catch(e){toast('ZigZag couldn’t write the file: '+e.message)}}
function sheetHTML(standalone){const P=getPlan();const b=P.bounds||{w:0,h:0};const m=minutes(P);
  const rowsH=P.blocks.map((s,i)=>`<tr><td class="n">${i+1}</td><td><span class="sw" style="--c:${s.color};background:${s.color}"></span></td><td>${esc(tname(s.color))}</td><td>${s.color.toUpperCase()}</td><td class="n">${s.stitches.toLocaleString()}</td></tr>`).join('');
  const body=`<h3>${esc(doc.name)} · thread order</h3><p class="meta">${fmt(b.w)} × ${fmt(b.h)} ${doc.units} · ${P.stitches.toLocaleString()} stitches · ${P.blocks.length} colour${P.blocks.length>1?'s':''} · ${P.trims} trims · ≈ ${Math.round(m)} min at ${doc.spm} spm · ${esc(fabName(doc.fabric))}${doc.quick?' · Quick sew (one colour)':''}</p>
  <table><thead><tr><th>Stop</th><th></th><th>Thread (${esc(doc.chart)})</th><th>Colour</th><th style="text-align:right">Stitches</th></tr></thead><tbody>${rowsH}</tbody></table>`;
  if(!standalone)return body;return`<!DOCTYPE html><html><head><meta charset="utf-8"><title>${esc(doc.name)} worksheet</title><style>body{font:14px/1.45 system-ui,sans-serif;margin:32px;color:#17201c}h3{font-size:22px;margin:0 0 4px}.meta{color:#66716c}table{border-collapse:collapse;width:100%;max-width:680px}th,td{border-bottom:1px solid #dce1de;padding:7px 6px;text-align:left}td.n{text-align:right}.sw{display:inline-block;width:18px;height:18px;border-radius:5px;border:1px solid rgba(0,0,0,.2)}</style></head><body>${body}<p class="meta">Load each thread in this order. Your machine stops at each colour change.</p></body></html>`}
function worksheet(){const s=$('#sheet');s.innerHTML=sheetHTML(false)+`<p class="muted" style="margin-top:10px">Load each thread in this order. A single-needle machine stops at every colour change.</p><div class="row"><button class="sbtn" id="wsCopy">Copy as text</button><button class="sbtn" id="wsDl">Download to print</button><button class="sbtn acc" id="wsX">Done</button></div>`;$('#sheetM').hidden=false;
  $('#wsX').onclick=()=>$('#sheetM').hidden=true;$('#wsDl').onclick=()=>offer(safeName()+' worksheet.html',sheetHTML(true));
  $('#wsCopy').onclick=async()=>{const P=getPlan();const txt=`${doc.name} thread order\n`+P.blocks.map((x,i)=>`${i+1}. ${tname(x.color)} (${x.color.toUpperCase()}) · ${x.stitches} stitches`).join('\n');try{await navigator.clipboard.writeText(txt);toast('Copied')}catch(e){toast('Copy isn’t allowed here')}}}
$('#sheetM').addEventListener('click',e=>{if(e.target.id==='sheetM')$('#sheetM').hidden=true});

/* =====================================================================
   start
   ===================================================================== */
let tt=0;function toast(m){const t=$('#toast');t.textContent=m;t.classList.add('show');clearTimeout(tt);tt=setTimeout(()=>t.classList.remove('show'),3200)}
const ro=new ResizeObserver(()=>draw());ro.observe(vp);
window.__ss={get doc(){return doc},set doc(v){doc=v;reindex()},get sel(){return sel},setSel:v=>{sel=v;panels();draw()},ENG,getPlan,cellsOf,eff,geo,addWall,doSlice,mergeSeam,wallToSlice,deleteWall,joinSel,makeBorder,setBorderDelta,pathfinder,setTool,pocketAt,fillPocket,node,shapes,view,home,panels,draw,change,undo,align,docToSVG,runPlan,angleTarget,autoSplitLines,autoSplit,selectCell,hitCell,W2S,setV:v=>{vmode=v;topbar();draw()},get zt(){return zt}};
function start(){try{const saved=localStorage.getItem('stitchstudio.v2');if(saved){const o=JSON.parse(saved);if(o&&Array.isArray(o.children)){doc=Object.assign(newDoc(),o);reindex()}}}catch(e){}
  if(!doc||!doc.children.length){if(SAMPLE)loadSample();else{doc=doc||newDoc();reindex()}}
  $('#boot').remove();setTool('select');panels();requestAnimationFrame(()=>home());engPill();
  engStart().then(async()=>{try{FABRICS=JSON.parse(await call('fabrics_json'))}catch(e){}runPlan()},e=>{ENG.err='the engine didn’t load ('+(e&&e.message||e)+')';engPill()})}
document.fonts&&document.fonts.ready?document.fonts.ready.then(start,start):start();
}
