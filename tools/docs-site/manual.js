const root=new URL('./visuals/',import.meta.url);
const menu=document.querySelector('#menu');
const chapters=document.querySelector('#chapters');
const landing=document.body.classList.contains('landing');
const key=document.querySelector('#search kbd');
if(!navigator.platform.includes('Mac')) key.textContent='Ctrl K';
if (!landing) {
  for (const section of chapters.querySelectorAll('details')) {
    if (!section.querySelector('[aria-current]') && section!==chapters.querySelector('details')) section.open=false;
  }
  menu.hidden=false;
  document.addEventListener('keydown',e=>{
    if(e.key==='Escape' && chapters.classList.contains('open')) {
      chapters.classList.remove('open');
      menu.setAttribute('aria-expanded','false');
      menu.focus();
    }
  });
}
function changeImage(frame,name,alt) {
  const img=frame.querySelector('img');
  img.src=new URL(name+'.png',root).href;
  img.alt=alt;
  const full=frame.querySelector('.expand');
  if (full) full.href=img.src;
}
for(const button of document.querySelectorAll('[data-bloom]')){
  button.hidden=false;
  button.onclick=()=>{
    const active=button.getAttribute('aria-pressed')!=='true';
    const panel=button.closest('.hero,figure');
    changeImage(panel,active?'relay':'off','The ring in Relay with bloom '+(active?'on':'off'));
    button.setAttribute('aria-pressed',String(active));
  };
}
for(const figure of document.querySelectorAll('.metal,.tour')){
  const controls=figure.querySelectorAll('button');
  figure.querySelectorAll('[hidden]').forEach(x=>x.hidden=false);
  for(const button of controls){
    button.onclick=()=>{
      controls.forEach(b=>b.setAttribute('aria-pressed',String(b===button)));
      if(button.dataset.info) {
        figure.querySelector('figcaption span').textContent=button.dataset.label+' — '+button.dataset.info;
      } else {
        const description=button.dataset.study.startsWith('brass')?'Metal sphere at roughness ':'Sunlit room at EV100 ';
        changeImage(figure,button.dataset.study,description+button.textContent);
      }
    };
  }
  figure.querySelector('.pin')?.click();
}
for(const pre of document.querySelectorAll('article pre')){
  const code=pre.querySelector('code');
  if(!code)continue;
  const bar=document.createElement('div');
  bar.className='code-head';
  bar.dataset.pagefindIgnore='';
  bar.textContent=code.className.replace('language-','').split(',')[0]||'Code';
  if (bar.textContent==='rust') {
    const source=code.textContent;
    const complete=/^fn main\s*\(/m.test(source);
    const sketch=document.body.dataset.id==='getting-started/a-small-2d-game'
      && source.includes('struct GamePlugin');
    const kind=complete?'program':sketch?'sketch':source.includes('#[cfg(test)]')?'test':'fragment';
    bar.textContent='Rust · '+kind;
  }
  if(navigator.clipboard){
    const copy=document.createElement('button');
    copy.textContent='Copy';
    copy.onclick=async()=>{
      try{await navigator.clipboard.writeText(code.textContent);copy.textContent='Copied';}
      catch{copy.textContent='Select code to copy';}
      setTimeout(()=>copy.textContent='Copy',2000);
    };
    bar.append(copy);
  }
  pre.before(bar);
}
const outline=[...document.querySelectorAll('.outline a')];
if(outline.length) {
  const headings=outline.map(a=>document.getElementById(decodeURIComponent(a.hash.slice(1))));
  let current;
  function update(){
    const active=headings.findLastIndex(h=>h && h.getBoundingClientRect().top<=112);
    if(active===current) return;
    outline[current]?.removeAttribute('aria-current');
    outline[active]?.setAttribute('aria-current','location');
    current=active;
  }
  update();
  addEventListener('scroll',update,{passive:true});
}

for (const study of document.querySelectorAll('.compare')) {
  const range=study.querySelector('input');
  const update=()=>{
    study.style.setProperty('--split',range.value+'%');
    range.setAttribute('aria-valuetext',range.value+'% without sun shadows');
  };
  range.oninput=update;
  update();
  study.querySelectorAll('[hidden]').forEach(x=>x.hidden=false);
}

for (const table of document.querySelectorAll('article table')) {
  const hint=document.createElement('small');
  hint.textContent='Scroll sideways for more columns ↔';
  hint.className='table-hint';
  hint.dataset.pagefindIgnore='';
  table.before(hint);
  const update=()=>{
    hint.hidden=table.scrollWidth<=table.clientWidth;
    if (hint.hidden) table.removeAttribute('tabindex');
    else table.tabIndex=0;
  };
  update();
  new ResizeObserver(update).observe(table);
}
