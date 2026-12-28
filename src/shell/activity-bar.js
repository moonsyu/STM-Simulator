
// Activity bar tooltips sit to the right of the icon, vertically centred (VS Code style).
export function setupActivityTips(bar,labelFor){
 const tip=document.createElement('div');tip.className='activity-tip';tip.setAttribute('role','tooltip');tip.id='activity-tip';tip.hidden=true;document.body.append(tip);
 let timer=null;
 const show=b=>{const text=labelFor(b.dataset.activity);if(!text)return;tip.textContent=text;tip.hidden=false;const r=b.getBoundingClientRect();tip.style.left=(r.right+6)+'px';tip.style.top=(r.top+r.height/2-tip.offsetHeight/2)+'px';b.setAttribute('aria-describedby','activity-tip');};
 const hide=()=>{clearTimeout(timer);tip.hidden=true;};
 bar.addEventListener('pointerover',e=>{const b=e.target.closest('[data-activity]');if(!b)return;clearTimeout(timer);timer=setTimeout(()=>show(b),tip.hidden?350:0);});
 bar.addEventListener('pointerout',e=>{const b=e.target.closest('[data-activity]');if(b&&!b.contains(e.relatedTarget))hide();});
 bar.addEventListener('focusin',e=>{const b=e.target.closest('[data-activity]');if(b&&b.matches(':focus-visible'))show(b);});
 bar.addEventListener('focusout',hide);bar.addEventListener('pointerdown',hide);bar.addEventListener('dragstart',hide);
}

// Drag-and-drop (and Alt+Arrow) reordering of the activity bar icons.
export function setupActivityDrag(top,onChange){
 let dragged=null;
 const order=()=>[...top.querySelectorAll('[data-activity]')].map(b=>b.dataset.activity);
 const clear=()=>top.querySelectorAll('.drop-before,.drop-after').forEach(b=>b.classList.remove('drop-before','drop-after'));
 top.addEventListener('dragstart',e=>{dragged=e.target.closest('[data-activity]');if(!dragged)return;e.dataTransfer.effectAllowed='move';e.dataTransfer.setData('text/plain',dragged.dataset.activity);dragged.classList.add('dragging');});
 top.addEventListener('dragover',e=>{if(!dragged)return;const b=e.target.closest('[data-activity]');e.preventDefault();e.dataTransfer.dropEffect='move';clear();if(b&&b!==dragged){const r=b.getBoundingClientRect();b.classList.add(e.clientY<r.top+r.height/2?'drop-before':'drop-after');}});
 top.addEventListener('dragleave',e=>{if(!top.contains(e.relatedTarget))clear();});
 top.addEventListener('drop',e=>{if(!dragged)return;e.preventDefault();const b=e.target.closest('[data-activity]');if(b&&b!==dragged){const r=b.getBoundingClientRect();if(e.clientY<r.top+r.height/2)b.before(dragged);else b.after(dragged);}else if(!b)top.append(dragged);clear();onChange(order());});
 top.addEventListener('dragend',()=>{dragged?.classList.remove('dragging');dragged=null;clear();});
 top.addEventListener('keydown',e=>{const b=e.target.closest('[data-activity]');if(!b||!e.altKey||!['ArrowUp','ArrowDown'].includes(e.key))return;e.preventDefault();if(e.key==='ArrowUp'&&b.previousElementSibling)b.previousElementSibling.before(b);else if(e.key==='ArrowDown'&&b.nextElementSibling)b.nextElementSibling.after(b);b.focus();onChange(order());});
}
