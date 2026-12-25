const $=id=>document.getElementById(id),paths={
person:'M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M4 21v-1a8 6 0 0 1 16 0v1Z',
community:'M15.5 8a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0M5.5 20a6.5 5.5 0 0 1 13 0ZM5 6a3 3 0 0 0 0 6M19 6a3 3 0 0 1 0 6M5 14q-4 0-4 5h1.5M19 14q4 0 4 5h-1.5',
shield:'M12 2l9 4v5c0 5-4 9-9 11-5-2-9-6-9-11V6Z M8 12l3 3 5-6',
keys:'M2 5h20v14H2zM6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 16h8',
paint:'M12 2a10 10 0 1 0 0 20c4 0-2-7 4-7h2c7 0 4-13-6-13ZM7 10h.2M11 6h.2M16 8h.2M6 15h.2',
home:'M3 21V10L12 3 21 10V21H15V14H9V21Z',search:'M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0M16 16l6 6',layers:'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',heart:'M12 21L3 12C-2 4 7 0 12 6C17 0 26 4 21 12Z',queue:'M8 6h13M8 12h13M8 18h13M3 6h1M3 12h1M3 18h1',settings:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0M12 1v3M12 20v3M1 12h3M20 12h3M4 4l2 2M18 18l2 2M4 20l2-2M18 6l2-2',tune:'M3 6h5m4 0h9M3 12h11m4 0h3M3 18h3m4 0h11M12 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M10 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0',left:'M15 4l-8 8 8 8',right:'M9 4l8 8-8 8',close:'M5 5l14 14M19 5L5 19',play:'M6 4v16l14-8z',pause:'M6 4h4v16H6zM14 4h4v16h-4z',prev:'M19 5v14L7 12zM5 5v14',next:'M5 5v14l12-7zM19 5v14',shuffle:'M3 6h3c5 0 6 12 11 12h4l-3-3m3 3-3 3M3 18h3l3-3M14 9l3-3h4l-3-3m3 3-3 3',repeat:'M3 11V8q0-3 3-3h14l-3-3m3 3-3 3M21 13v3q0 3-3 3H4l3 3m-3-3 3-3',mute:'M3 9h4l5-5v16l-5-5H3zM16 8q4 4 0 8M19 4q7 8 0 16',silent:'M3 9h4l5-5v16l-5-5H3zM16 9l6 6m0-6-6 6'}
const icon=(k,fill=false)=>'<svg viewBox="0 0 24 24" fill="'+(fill||['play','pause','next','prev'].includes(k)?'currentColor':'none')+'" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[k]+'"/></svg>'
const tracks=[['Орбита','ЛУЧ',939,89,295,278],['Высота','Air',1254,149,154,193],['Цветы','Луна',1440,161,146,185],['Вдох','Lieu',643,165,110,174],['Бег','Kiro',788,146,109,192],['flowers','Lieu',307,468,175,146],['call me maybe','maiki',540,468,173,146],['Море','МЫ',770,467,172,147],['Ночь','Луна',1000,468,170,146],['Дом','ЛУЧ',1229,467,170,147],['Air','Kiro',1458,467,170,147],['ЛУЧ','',32,575,55,55],['Луна','',101,575,55,55],['Kiro','',170,575,55,55],['Премьера','',304,737,100,77],['Дежавю','',755,737,102,77],['Мой микс','',1205,738,103,76]]
function art(n){let m=[0,1,2,3,4,-1,8,6,5,-1,7,-1,-1,-1,0,8,2][n];if(m>=0)return '--album:1;background-size:301% 301%;background-position:'+[.25,50,99.75][m%3]+'% '+[.25,50,99.75][Math.floor(m/3)]+'%';let [,,x,y,w,h]=tracks[n];return '--original:1;background-size:'+167200/w+'% '+94100/h+'%;background-position:'+100*x/(1672-w)+'% '+100*y/(941-h)+'%'}
const pic=n=>'<i style="'+art(n)+'"></i>',info=n=>'<span><b>'+tracks[n][0]+'</b><small>'+tracks[n][1]+'</small></span>',btn=(a,k,t)=>'<button '+a+' title="'+t+'">'+icon(k)+'</button>'
const pages=['Главная','Поиск','Коллекция','Мне нравится','Очередь'],all=Array.from({length:11},(_,i)=>i),modes=['Всё','Бодрая','Спокойная'],lists=[all,[4,1,6,0,8,10],[2,3,7,5,9]],services=['Яндекс Музыка','Spotify','SoundCloud']
let cur=0,mode=0,order=all,playing=false,sec=0,loop=false,random=false,offset=0,service=-1,liked=new Set([2,7]),historyList=[0],idx=0,page=0,lastVol=65,local=false
const audio=new Audio()
$('nav').innerHTML=pages.map((p,i)=>'<button title="'+p+'" data-page="'+p+'">'+icon(['home','search','layers','heart','queue'][i])+'<span>'+p+'</span></button>').join('')
$('artists').innerHTML=[11,12,13].map(n=>'<button title="'+tracks[n][0]+'" data-artist="'+n+'" style="'+art(n)+'"></button>').join('')
$('people').innerHTML=[11,12,13].map(pic).join('')
$('settings').innerHTML=icon('settings')+'<span>Настройки</span>'
$('historyBtns').innerHTML=btn('id="back"','left','Назад')+btn('id="forward"','right','Вперёд')
$('find').insertAdjacentHTML('afterbegin',icon('search'))
for(let k of ['prev','next','queue','shuffle','repeat','mute'])$(k).innerHTML=icon(k)

let washIndex=0,painted='';const motion={items:new Map(),frame:0,last:0,current:-1,ms:1050,elapsed:0}
const ease=x=>(x=Math.max(0,Math.min(1,x)),x*x*(3-2*x))
function sample(item,u){
 const s={...item,v:null}
  const a=s.from,b=s.goal
 const p=s.lead?ease((u-.17)/.83):s.retire?ease(u/.82):ease((u-.05)/.93)
 const arc=Math.sin(Math.PI*p)
 s.v=a.map((v,i)=>v+(b[i]-v)*p)
 if(s.lead){
 const split=ease(u/.31)*(1-ease((u-.31)/.55))
 s.v[0]+=s.side*split*s.spread
 s.v[1]+=s.side*(split*14-arc*12)
 s.v[2]+=arc*.105
 s.v[3]-=arc*14+split*3
 s.v[5]+=s.side*arc*5
 }else if(s.retire){
 const slip=ease(u/.33)*(1-ease((u-.33)/.49))
 s.v[0]-=s.side*slip*27
 s.v[1]-=s.side*slip*22
 s.v[2]-=slip*.105
 s.v[3]+=slip*5
 s.v[5]-=s.side*slip*4
 }else if(!s.out){s.v[3]-=arc*2.7}

 return s.v
}
function pose(v){
 const [x,r,size,y,alpha,tilt]=v
 return {transform:'translate3d('+x+'%,'+y+'%,0) perspective(1350px) rotateY('+r+'deg) rotateZ('+tilt+'deg) scale('+size+')',opacity:alpha}
}
function drawCase(s){Object.assign(s.el.style,pose(s.v),{zIndex:s.z})}
function launch(instant){
 const id=++motion.serial
 motion.frame=instant?0:id
 function layers(){for(const s of motion.items.values()){s.z=s.out?0:50-Math.abs(s.d)*10;s.el.style.zIndex=s.z}}
 if(instant){layers();return}
 motion.layer=setTimeout(layers,motion.ms*.33)
 for(const [key,s] of motion.items){
 const frames=Array.from({length:41},(_,i)=>pose(sample(s,i/40)))
 Object.assign(s.el.style,pose(s.goal))
 let anim=s.el.animate(frames,{duration:motion.ms,easing:'linear',fill:'backwards'})
 s.anim=anim
 anim.onfinish=()=>{
 if(s.anim!==anim)return
 s.anim=null;s.v=s.goal.slice()
 if(s.out){s.el.remove();motion.items.delete(key)}
 if(motion.frame===id)motion.frame=0
 }
 }
}
motion.serial=0
function fan(){
 const ds=order.length>=5?[-2,-1,0,1,2]:order.length===4?[-1,0,1,2]:order.length===3?[-1,0,1]:order.length===2?[0,1]:[0]
 const ids=ds.map(d=>order[(order.indexOf(cur)+d+order.length)%order.length])
 const instant=!window.Element?.prototype.animate||!motion.ms||page!==0
 const signature=ids.join('/')+'@'+cur
 if(motion.signature===signature&&!instant){$('moods').innerHTML=moodKeys();return}
 motion.signature=signature
 const old=motion.current, incoming=motion.items.get(cur)
 const side=Math.sign(incoming?.v[0]||incoming?.d||1)
 const interrupted=!!motion.frame;clearTimeout(motion.layer);for(const s of motion.items.values()){if(s.anim){const p=s.anim.effect.getComputedTiming().progress;if(p!=null)s.v=sample(s,p);s.anim.cancel();s.anim=null}}
 for(const [n,s] of motion.items){
 s.from=s.v.slice();s.lead=s.retire=false;s.side=side
 if(!ids.includes(n)){
 s.out=true;s.el.style.pointerEvents='none';s.el.tabIndex=-1
 const sign=Math.sign(s.v[0])||-side
 s.goal=[sign*137,sign*67,.55,10,0,sign*7]
 if(instant){s.el.remove();motion.items.delete(n)}
 }}
 ids.forEach((n,j)=>{
 const d=ds[j],k=Math.abs(d)
 let s=motion.items.get(n)
 const goal=[d*(k===1?58:48),Math.sign(d)*(k===1?39:45),[1,.87,.76][k],[0,2,4][k],1,0]
 if(!s){
 const el=document.createElement('button');el.className='case';el.id='case'+n;el.dataset.song=n;el.title=tracks[n][0];el.innerHTML=pic(n)+'<em></em>';$('fan').append(el)
 const dir=Math.sign(d)||side
 s={el,v:[d?dir*132:dir*67,dir*59,.65,9,0,dir*6],z:0}
 s.from=s.v.slice();motion.items.set(n,s)
 }
 s.out=false;s.d=d;s.goal=goal;s.side=side;s.lead=!d;s.retire=n===old&&old!==cur
 s.spread=interrupted?7:Math.max(0,83-Math.abs(s.v[0]))
 s.el.style.pointerEvents='';s.el.tabIndex=0;s.el.dataset.slot=d
 if(instant){s.v=goal.slice();s.z=50-10*k}
 drawCase(s)
 })
 motion.current=cur;motion.elapsed=0;motion.last=0
 launch(instant)
 
 $('moods').innerHTML=moodKeys()
}

function rows(ids){return ids.map(n=>'<button class="row '+(cur===n?'active':'')+'" data-song="'+n+'">'+pic(n)+info(n)+'<span class="push">'+icon(cur===n&&playing?'pause':'play')+'</span></button>').join('')||'<p>Здесь пока пусто</p>'}
function tiles(ids){return '<div class="cards">'+ids.map(n=>'<button class="tile" data-song="'+n+'">'+pic(n)+info(n)+'</button>').join('')+'</div>'}
function mix(i){return Array.from({length:6},(_,j)=>(i*4+j*3+(service+1)*2)%11)}
function baseRender(){
$('hero').hidden=page!==0
document.querySelectorAll('nav button').forEach((el,i)=>el.classList.toggle('active',i===page))
$('back').disabled=!idx;$('forward').disabled=idx===historyList.length-1
let q=$('query').value.toLowerCase().trim(),ids=page===3?[...liked]:page===1?all.filter(n=>tracks[n].slice(0,2).join(' ').toLowerCase().includes(q)):all
let s='<section><div class="heading flex"><h2>'+(page?pages[page]:'Недавно слушали')+'</h2>'
if(page)s+='</div>'+(page===4?rows(order):ids.length?tiles(ids):page===1?'Ничего не найдено':'Нажми на сердце в плеере, чтобы добавить трек.')
else s+=btn('class="push" data-shift="-1"','left','Предыдущие')+btn('data-shift="1"','right','Следующие')+'</div>'+tiles(Array.from({length:6},(_,i)=>(i+5+offset)%11))+'<div class="heading flex"><h2>Для вас</h2><div class="services flex">'+services.map((v,i)=>'<button class="'+(service===i?'chosen':'')+'" data-service="'+i+'"><i class="dot" style="background:'+['#ffb400','#13bd61','#ff5400'][i]+'"></i>'+v+'</button>').join('')+'</div></div><div class="mixes">'+[0,1,2].map(i=>'<button class="mix" data-mix="'+i+'">'+pic(14+(i+service+1)%3)+'<span><b>'+tracks[14+i][0]+'</b><small>'+tracks[mix(i)[0]][1]+' и другие</small></span><span class="push">'+icon('right')+'</span></button>').join('')+'</div>'
$('content').innerHTML=s+'</section>'
}
function go(p,save=true){closeHints();if(p!==1)kind=0;if(save&&p!==page){historyList.splice(++idx,Infinity,p)}page=p;if(p!==1)$('query').value='';render();if(p===1){$('query').focus();closeHints()}window.scrollTo(0,0)}
function duration(){return local?audio.duration:222-cur*5}
function fmt(t){return Math.floor(t/60)+':'+String(Math.floor(t%60)).padStart(2,'0')}
function progress(){syncClock();$('wave').style.setProperty('--pos',(100*sec/duration())+'%');$('seek').max=duration();$('seek').value=sec;$('time').textContent=fmt(sec);$('end').textContent=fmt(duration());}
function baseUpdate(){
document.body.classList.toggle('playing',playing)
$('play').innerHTML=icon(playing?'pause':'play');$('listen').innerHTML=$('play').innerHTML;$('listen').title=playing?'Пауза':'Слушать';$('listen').setAttribute?.('aria-label',$('listen').title)
$('like').innerHTML=icon('heart',liked.has(cur));$('like').style.color=liked.has(cur)?'#fc3664':'';$('like').disabled=local;$('like').setAttribute?.('aria-pressed',String(liked.has(cur)));$('dislike').disabled=local;$('dislike').innerHTML=icon('down',hiddenSongs.has(cur));$('dislike').setAttribute?.('aria-pressed',String(hiddenSongs.has(cur)))
fan();progress();if(page===4||page===3)render()
}
function song(n){audio.pause();local=false;if(!order.includes(n)){mode=0;order=all}cur=n;sec=0;playing=true;update()}
function step(d){let ids=order.filter(n=>!hiddenSongs.has(n));if(!ids.length)return;let i=ids.indexOf(cur);song(ids[(i+(random&&ids.length>1?1+Math.floor(Math.random()*(ids.length-1)):d)+ids.length)%ids.length])}
function toggle(){playing=!playing;if(local){if(playing)audio.play().catch(()=>{playing=false;update()});else audio.pause()}update()}
$('play').onclick=$('listen').onclick=toggle;$('next').onclick=()=>step(1);$('prev').onclick=()=>step(-1)
$('repeat').onclick=()=>{$('repeat').classList.toggle('chosen',loop=!loop);audio.loop=loop}
$('shuffle').onclick=()=>$('shuffle').classList.toggle('chosen',random=!random)
$('like').onclick=()=>{hiddenSongs.delete(cur);liked.has(cur)?liked.delete(cur):liked.add(cur);update()}
$('seek').oninput=e=>{sec=+e.target.value;if(local)audio.currentTime=sec;progress()}
function volume(){$('level').textContent=$('volume').value+'%';$('volume').style.setProperty('--level',$('volume').value+'%');audio.volume=$('volume').value/100;$('mute').innerHTML=icon(audio.volume?'mute':'silent');if($('popLevel')){$('popLevel').value=$('volume').value;$('popSpeaker').innerHTML=$('mute').innerHTML}}
$('volume').oninput=volume;$('mute').onclick=()=>{if(audio.volume){lastVol=$('volume').value;$('volume').value=0}else $('volume').value=lastVol;volume()}
$('query').oninput=()=>{if(page!==1)go(1);else render()}
$('back').onclick=()=>go(historyList[--idx],false);$('forward').onclick=()=>go(historyList[++idx],false)
const modal=$('modal')
function popup(title,body){closeHints();dismiss();if(modal.open)modal.close();modal.style && (modal.style.cssText='');modal.className="";modal.innerHTML='<div class="flex heading"><h2>'+title+'</h2>'+btn('class="push" id="close"','close','Закрыть')+'</div>'+body;$('close').onclick=()=>modal.close();modal.showModal()}
$('queue').onclick=()=>popup('Очередь',rows(order.slice(order.indexOf(cur)).concat(order.slice(0,order.indexOf(cur)))))
$('now').onclick=()=>go(0)
$('jam').onclick=()=>popup('Volna Jam','<p>Демо совместной очереди. Участники не подключены.</p>'+rows(order.slice(0,5)))
$('settings').onclick=()=>{
popup('Настройки','<div class="flex setting">Оформление<select id="theme"><option>Светлое</option><option>Тёмное</option></select></div><p>Демо-треки показывают работу плеера без звука. Для прослушивания выбери свой аудиофайл.</p><input type="file" id="file" accept="audio/*"><p id="error"></p>')
$('theme').selectedIndex=+document.body.classList.contains('dark')
$('theme').onchange=e=>document.body.classList.toggle('dark',!!e.target.selectedIndex)
$('file').onchange=e=>{let f=e.target.files[0];if(!f)return;playing=false;local=false;update();if(audio.src)URL.revokeObjectURL(audio.src);audio.onerror=()=>{if($('error'))$('error').textContent='Не удалось открыть файл'};audio.onloadedmetadata=()=>{if(!Number.isFinite(audio.duration))return;local=true;sec=0;modal.close();toggle()};audio.src=URL.createObjectURL(f)}
}
document.addEventListener('click',e=>{
let el=e.target.closest('button');if(!el)return;let d=el.dataset
if(d.page)go(pages.indexOf(d.page))
if(d.artist)artist(tracks[d.artist][0])
if(d.song){modal.close();+d.song===cur&&!local?toggle():song(+d.song)}
if(d.mode){mode=+d.mode;flow();$('moods').innerHTML=moodKeys()}
if(d.shift){offset=(offset+11+Number(d.shift))%11;render()}
if(d.service){service=service===+d.service?-1:+d.service;render()}
if(d.mix)collection(tracks[14+Number(d.mix)][0],mix(+d.mix))
})
document.onkeydown=e=>{if(modal.open||e.target.matches('input,select')||e.altKey||e.ctrlKey)return;if(e.code==='Space'&&!e.target.closest('button')){e.preventDefault();toggle()}if(e.key==='ArrowRight')step(1);if(e.key==='ArrowLeft')step(-1)}
setInterval(()=>{if(!playing)return;if(local)sec=audio.currentTime;else if(++sec>=duration()){if(loop)sec=0;else if(!repeatMode&&order.indexOf(cur)===order.length-1){sec=0;playing=false;update()}else step(1)}progress()},1000)
audio.onended=()=>{playing=false;sec=0;audio.currentTime=0;update()}
Object.assign(paths,{users:'M14 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M2 21v-2q0-5 8-5t8 5v2M17 4q6 3 0 7M20 15q3 1 3 6',cup:'M6 3h12v5q0 7-6 7T6 8zM6 5H2q0 7 5 7m11-7h4q0 7-5 7M12 15v6m-5 0h10',bell:'M4 17h16l-2-4V9a6 6 0 0 0-12 0v4zM10 20q2 3 4 0',mini:'M2 4h20v16H2zM12 12h7v5h-7z',lyrics:'M4 4h16v13H9l-5 4zM8 9h8M8 13h5',disc:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0M5 12q0-6 7-7',plus:'M4 12h16M12 4v16',refresh:'M20 10a8 8 0 1 0-1 7M20 4v6h-6',flag:'M5 22V3h14l-3 5 3 6H5'})
let repeatMode=0,sourceSet=new Set([0,1,2]),sourceOverride={},showSource=true,tab=0,group=0,searchType=0,played=[],friends=new Set(),pins=[11,12,13],saved=[],spotify=new Set([1,6]),sc=new Set([3]),jam=[],messages=[],room='',badges=new Set(),mods=new Set(),quality=0,speed=0,gains=Array(10).fill(0),ctx,filters=[],keys=['Space','ArrowLeft','ArrowRight'],capture=-1,activePreset=0,mins=0,hiddenSongs=new Set(),demoAccounts=new Set([0]),currentList=[],currentTitle='',recentQueries=[]
const esc=t=>String(t).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const B=(a,t,c='')=>'<button class="'+c+'" data-act="'+a+'">'+t+'</button>',I=(a,k,title)=>btn('data-act="'+a+'"',k,title),P=(a,items,v)=>'<div class="pills">'+items.map((t,i)=>B(a+':'+i,t,i===v?'chosen':'')).join('')+'</div>',H=t=>'<h2 class="group">'+t+'</h2>',wrap=t=>'<section>'+t+'</section>',grid=t=>'<div class="grid3">'+t+'</div>',panel=(a,t,sub,img,tone='#375cff66')=>B(a,(typeof img==='number'?pic(img):icon(img))+'<b>'+esc(t)+'</b><small>'+esc(sub)+'</small>','panel').replace('class="panel"','class="panel" style="--tone:'+tone+'"'),field=(t,v)=>'<div class="setting flex">'+t+v+'</div>',check=(a,t,v)=>field(t,'<input type="checkbox" data-act="'+a+'" '+(v?'checked':'')+'>'),src=n=>sourceOverride[n]??n%3,short=['ЯМ','SP','SC']
pages.push('Сообщество','Достижения','Spotify Лайки')
modes[0]='Моя волна';modes.push('Весёлая','Грустная');lists.push([6,1,5,10,0,4],[8,3,7,9,2,0])
$('nav').innerHTML=[1,0,2,5,6,3,7].map(i=>'<button title="'+pages[i]+'" data-page="'+pages[i]+'">'+icon(['home','search','layers','heart','queue','community','cup','disc'][i])+'<span>'+pages[i]+'</span></button>').join('')
$('settings').innerHTML=icon('settings')+'<span>Настройки</span>'
$('account').innerHTML='<small id="stats"></small>'+B('profile',icon('person')+'<span>Профиль Volna ID</span>')+'<div class="flex">'+I('accounts','disc','Аккаунты и сеть')+I('dpi','tune','Обход DPI')+I('bug','flag','Сообщить о проблеме')+'</div>'
$('historyBtns').insertAdjacentHTML('beforeend',I('refresh','refresh','Обновить'))
$('jam').insertAdjacentHTML('afterend',I('alerts','bell','Уведомления')+I('settings','settings','Настройки'))
$('extras').innerHTML=I('eq','tune','Эквалайзер и качество звука')+I('mini','mini','Мини-плеер')+I('lyrics','lyrics','Текст песни')+I('drain','disc','Сцена DrainWave')
$('shake').innerHTML=icon('refresh');$('wavePrev').innerHTML=icon('prev');$('waveNext').innerHTML=icon('next')
function pinned(){artistList()}
function moodKeys(){return modes.map((m,i)=>'<button data-mode="'+i+'" aria-pressed="'+(mode===i)+'" class="'+(mode===i?'chosen':'')+'">'+(i?m:'Всё')+'</button>').join('')}
function sources(){$('sources').innerHTML=[0,2,1].map(n=>B('source:'+n,'<i class="dot" style="background:'+['#ffb900','#1ed760','#ff5500'][n]+'"></i>'+['ЯМ','Spotify','SC'][n],sourceSet.has(n)?'chosen':'')).join('')}
function flow(shuffle=false){let a=[...new Set([...lists[mode],...all])].filter(n=>sourceSet.has(src(n))&&!hiddenSongs.has(n));if(!a.length)return popup('Моя волна','Выбери другую площадку или верни скрытые треки в настройках.');if(!mode&&sourceSet.size===3&&!hiddenSongs.size)a=[...all];if(shuffle){a.sort(()=>Math.random()-.5);if(a.length>1&&a[0]===cur)a.push(a.shift())};order=a;song(a[0])}
function list(ids){return ids.map(n=>'<div class="row flex">'+B('song:'+n,pic(n)+info(n))+'<small>'+short[src(n)]+'</small>'+btn('data-act="heart:'+n+'" style="color:'+(liked.has(n)?'#fc577b':'inherit')+'"','heart','Мне нравится')+I('add:'+n,'plus','В плейлист или Jam')+B('options:'+n,'•••')+'</div>').join('')||'<p class="muted">Здесь пока нет треков</p>'}
function collection(title,ids){currentList=[...ids];currentTitle=title;popup(esc(title),(ids.length?'<div class="pills">'+B('start',icon('play')+'Слушать')+B('mixup',icon('shuffle')+'Перемешать')+B('save','К себе')+'</div>':'')+list(ids))}
function artist(t){let n=tracks.findIndex((a,i)=>i>=11&&a[0]===t);popup(t,(n<0?'':B('pin:'+n,pins.includes(n)?'Открепить':'Закрепить','pill'))+H('Популярные треки')+list(all.filter(i=>tracks[i][1]===t)))}
function library(){return H('Коллекция')+grid(panel('likes','Мне нравится',liked.size+' · Яндекс Музыка','heart','#fa417944')+panel('sc','Лайки SoundCloud',sc.size+' · SoundCloud','disc','#ff641855')+panel('spotify','Spotify Лайки',spotify.size+' · Spotify','layers','#10cc6855'))+H('Смешанные плейлисты')+grid(panel('new','Создать','ЯМ + SC + SP','plus')+saved.map((p,i)=>panel('saved:'+i,p.name,p.ids.length+' треков',p.ids[0]??14)).join(''))+H('Плейлисты Яндекс Музыки')+mixCards(0)+H('Плейлисты Spotify')+mixCards(1)}
function mixCards(n){return grid([0,1,2].map((x,i)=>panel('collection:'+(n*3+i),tracks[14+(i+n)%3][0],services[n%3],14+(i+n)%3)).join(''))}
const cats=['Все','Мемные','Jam и Сообщество','Прослушивание','Площадки','Коллекция','Визуал'],awards=['На повторе','Вместе громче','Первая волна','Три источника','Коллекционер','В центре сцены']
function community(){return H('Сообщество')+P('community',['Популярные','Для тебя','Новые','Топ','Люди'],tab)+(tab<3?mixCards(tab):[11,12,13].map((n,i)=>'<div class="row flex">'+B('person:'+n,(tab===3?'#'+(i+1):'')+pic(n)+tracks[n][0])+B('friend:'+n,friends.has(n)?'Заявка отправлена':'Добавить в друзья','pill')+'</div>').join(''))}
function achievements(){return H('Достижения')+field('Витрина · '+([...badges].map(i=>awards[i]).join('  ·  ')||'Выбери бейдж'),B('clearBadges','Скрыть все','pill'))+P('category',cats,group)+grid(awards.map((a,i)=>!group||group===i+1?panel('badge:'+i,a,badges.has(i)?'На витрине ✓':cats[i+1],'cup',badges.has(i)?'#ffc24777':'#7b77ff44'):'').join(''))}
function previousSearch(){let q=$('query').value.toLowerCase().trim(),ids=all.filter(n=>tracks[n].slice(0,2).join(' ').toLowerCase().includes(q)&&(searchType===0||src(n)===searchType-1));return H('Поиск')+P('filter',['Все',...services],searchType)+(!q?H('История поиска')+'<div class="pills">'+recentQueries.map((t,i)=>B('query:'+i,esc(t))).join('')+B('clear','Очистить')+'</div>'+H('Недавно прослушанные')+list(played.length?played:ids.slice(0,5)):!ids.length?'Ничего не найдено':H('Исполнители')+'<div class="pills">'+[...new Set(ids.map(n=>tracks[n][1]))].map(t=>B('artist:'+tracks.findIndex(a=>a[1]===t),t)).join('')+'</div>'+H('Треки')+list(ids)+H('Альбомы')+grid(ids.map(n=>panel('album:'+n,tracks[n][0],tracks[n][1],n)).join('')))}
function render(){
if(page===0){baseRender();$('content').insertAdjacentHTML('beforeend',wrap(H('Новые релизы')+'<div class="cards">'+[4,3,1,2,0,7].map(n=>B('album:'+n,pic(n)+info(n),'tile')).join('')+'</div>'+H('Чарт Яндекс Музыки')+'<div class="chart">'+list(all.slice(0,10))+'</div>'))}
else{$('hero').hidden=true;$('back').disabled=!idx;$('forward').disabled=idx===historyList.length-1;$('content').innerHTML=wrap(page===1?search():page===2?library():page===5?community():page===6?achievements():H(pages[page])+list(page===3?[...liked]:page===7?[...spotify]:order))}
document.querySelectorAll('nav button').forEach(el=>el.classList.toggle('active',el.dataset.page===pages[page]))
}
function update(){baseUpdate();if(playing&&!local)played=[cur,...played.filter(n=>n!==cur)];$('now').innerHTML=B('full',pic(cur))+'<div>'+B('label','<b>'+(local?'Мой файл':tracks[cur][0])+'</b>'+(showSource&&!local?'<em class="badge">'+short[src(cur)]+'</em>':''))+B(local?'file':'artist:'+cur,'<small>'+(local?'С компьютера':tracks[cur][1])+'</small>')+'</div>';sources();if($('stageBody'))stageBody()}
function stageBody(){let a=$('stageBody');if(['mini','full'].includes(a.dataset.kind))return smallView();a.innerHTML='<div class="flex" style="justify-content:center;flex-direction:'+(a.dataset.kind==='mini'?'row':'column')+'"><i class="heroArt" style="'+art(cur)+'"></i>'+(local?'Мой файл':info(cur))+'</div><div class="controls flex">'+I('prev','prev','Назад')+I('toggle',playing?'pause':'play','Пуск / пауза')+I('next','next','Далее')+I('queue','queue','Очередь')+'</div>'}
function stage(k){popup(k==='mini'?'Мини-плеер':k==='drain'?'DrainWave':k==='zen'?'Zen':'Сейчас играет','<div id="stageBody" data-kind="'+k+'"></div>');modal.className=k==='mini'?'mini':'stage '+k;stageBody();if(k==='mini'){modal.close();modal.show();moveMini()}}
function drawer(t,s){popup(t,s);modal.className='drawer'}
function menu(n){let a=['Скачать трек','Скачать обложку','Копировать название','Поделиться ссылкой','Другой источник аудио','Полноэкранный плеер','Zen режим','Не нравится','Открыть альбом','В смешанный плейлист','В очередь Jam'];drawer('Дополнительно',a.map((t,i)=>B('item:'+n+':'+i,t,'row')).join('')+P('tool',['EQ','Мини','Текст','DrainWave','Очередь'],-1))}
const presets=['Ровный','Bass Boost','Вокал','Электроника','Рок','Lo-Fi','Ночной'],values=[[0,0,0,0,0,0,0,0,0,0],[7,6,4,2,0,0,1,2,2,1],[-3,-2,-1,1,3,5,5,3,1,0],[6,5,2,0,-2,0,2,4,5,6],[5,4,2,0,-1,0,2,4,4,3],[3,4,2,1,0,-1,-3,-5,-7,-9],[-4,-2,0,2,3,3,2,1,-1,-3]],freq=[32,64,125,250,500,1000,2000,4000,8000,16000]
let kind=0,enabled=true,rate=1,echo=0,wet
function search(){
 const norm=t=>t.toLowerCase().replaceAll('ё','е').trim(),q=norm($('query').value)
 const hit=t=>norm(t).includes(q),on=n=>!searchType||src(n)===searchType-1
 const songs=all.filter(n=>on(n)&&hit(tracks[n].slice(0,2).join(' ')))
 const artists=[...new Set(all.filter(on).map(n=>tracks[n][1]))].filter(hit)
 const playlists=[14,15,16].map((n,i)=>({name:tracks[n][0],ids:mix(i),id:'collection:'+i,cover:n})).concat(saved.map((p,i)=>({...p,id:'saved:'+i,cover:p.ids[0]??14}))).filter(p=>hit(p.name)&&(!searchType||p.ids.some(on)))
 let top=H('Поиск')+P('kind',['Всё','Треки','Артисты','Альбомы','Плейлисты'],kind)+P('filter',['Все',...services],searchType)
 let out=''
 if(!kind&&!q)out+=H('Недавнее')+'<div class="pills">'+recentQueries.map((t,i)=>B('query:'+i,esc(t))).join('')+(recentQueries.length?B('clear','Очистить'):'')+'</div>'+list((played.length?played:all).filter(on).slice(0,4))
 if((!kind||kind===1)&&songs.length&&(kind||q))out+=H('Треки')+list(songs)
 if((!kind||kind===2)&&artists.length)out+=H('Артисты')+grid(artists.map(t=>{let n=tracks.findIndex(a=>a[1]===t),portrait=tracks.findIndex((a,i)=>i>=11&&i<14&&a[0]===t);return panel('artist:'+n,t,'Артист',portrait>=0?portrait:n)}).join(''))
 if((!kind||kind===3)&&songs.length)out+=H('Альбомы')+grid(songs.map(n=>panel('album:'+n,tracks[n][0],tracks[n][1],n)).join(''))
 if((!kind||kind===4)&&playlists.length)out+=H('Плейлисты')+grid(playlists.map(p=>panel(p.id,p.name,p.ids.length+' треков',p.cover)).join(''))
 return top+'<div aria-live="polite">'+(out||'<p class="muted">Ничего не найдено. Попробуй другую площадку или категорию.</p>')+'</div>'
}
function qualityLabel(){$('flac').innerHTML=icon('tune')+['FLAC','320','192'][quality]}
qualityLabel();$('smallPlayer').innerHTML=icon('mini')
function sound(){
 if(!ctx&&window.AudioContext){
 ctx=new AudioContext();let a=ctx.createMediaElementSource(audio)
 filters=freq.map(f=>{let b=ctx.createBiquadFilter();b.type='peaking';b.frequency.value=f;a.connect(b);a=b;return b})
 a.connect(ctx.destination);wet=ctx.createGain();let delay=ctx.createDelay(),feedback=ctx.createGain();feedback.gain.value=.32;delay.delayTime.value=.135
 a.connect(delay);delay.connect(feedback);feedback.connect(delay);delay.connect(wet);wet.connect(ctx.destination)
 }
 if(ctx){ctx.resume();wet.gain.setTargetAtTime(echo*.6,ctx.currentTime,.02)}
 filters.forEach((f,i)=>f.gain.setTargetAtTime(enabled?gains[i]:0,ctx.currentTime,.02))
 audio.preservesPitch=false;audio.playbackRate=rate
}
function chart(){
 const points=gains.map((v,i)=>[12+64*i,42-(enabled?v:0)*2.8])
 return '<svg viewBox="0 0 600 84" preserveAspectRatio="none"><defs><linearGradient id="fadeEq" x2="0" y2="1"><stop stop-color="currentColor" stop-opacity=".32"/><stop offset="1" stop-color="currentColor" stop-opacity="0"/></linearGradient></defs><path d="M0 42H600" stroke="currentColor" opacity=".3" stroke-dasharray="4 5"/><path d="M12 84L'+points.join(' ')+'L588 84Z" fill="url(#fadeEq)"/><polyline points="'+points.join(' ')+'" fill="none" stroke="currentColor" stroke-width="2"/>'+points.map(p=>'<circle cx="'+p[0]+'" cy="'+p[1]+'" r="3.5" fill="currentColor"/>').join('')+'</svg>'
}
function eq(){
 const bands=freq.map((f,i)=>'<div><output id="g'+i+'">'+gains[i]+'</output><input type="range" min="-12" max="12" value="'+gains[i]+'" data-band="'+i+'" aria-label="'+f+' Гц" '+(enabled?'':'disabled')+'><small>'+(f>=1000?f/1000+'K':f)+'</small></div>').join('')
 const body='<div class="eqHead"><div><small>Профиль звука</small><strong id="shapeName">'+(presets[activePreset]||'Вручную')+'</strong></div>'+B('preset:0',icon('refresh')+'Сброс','push resetEq')+'<button role="switch" aria-label="Эквалайзер" aria-checked="'+enabled+'" data-act="eqPower"><i class="toggle"></i></button></div>'+P('preset',presets,activePreset)+'<div class="consoleEQ"><div id="curve">'+chart()+'</div><div class="bands">'+bands+'</div></div><div class="lowerEq"><div><b>Качество потока</b>'+P('quality',['FLAC','320 кбит/с','192 кбит/с'],quality)+'<small>Выбор качества в макете</small></div><div><b>Эффекты</b>'+P('speed',['Обычный','Slowed','Deep','Nightcore'],speed)+'<div class="fxRow">Скорость<input id="rate" type="range" min=".5" max="1.5" step=".01" value="'+rate+'"><output id="rateVal">'+rate.toFixed(2)+'×</output>Эхо<input id="echo" type="range" min="0" max="1" step=".01" value="'+echo+'"><output id="echoVal">'+Math.round(echo*100)+'%</output></div></div></div>'
 if(modal.open&&modal.className==='studioEq')$('eqBody').innerHTML=body
 else{popup('Эквалайзер','<div id="eqBody">'+body+'</div>');modal.className='studioEq'}
}

modal.oninput=e=>{
 const x=e.target,i=x.dataset.band
 if(i!==undefined){gains[i]=+x.value;$('g'+i).textContent=x.value;activePreset=-1;$('shapeName').textContent='Вручную';$('curve').innerHTML=chart();document.querySelectorAll('[data-act^="preset:"]').forEach(b=>b.classList.remove('chosen'));sound()}
 if(x.id==='rate'||x.id==='echo'){rate=+$('rate').value;echo=+$('echo').value;$('rateVal').textContent=rate.toFixed(2)+'×';$('echoVal').textContent=Math.round(echo*100)+'%';speed=-1;document.querySelectorAll('[data-act^="speed:"]').forEach(b=>b.classList.remove('chosen'));sound()}
}
function syncClock(){if(!modal.open||!['mini','stage full'].includes(modal.className)||!$('miniSeek'))return
 $('miniSeek').max=duration();$('miniSeek').value=sec;$('miniTime').textContent=fmt(sec);$('miniEnd').textContent=fmt(duration())
}
function smallView(){
 const root=$('stageBody'),mini=root.dataset.kind==='mini'
 const title=local?'Мой файл':tracks[cur][0],artistName=local?'С компьютера':tracks[cur][1]
 const key=(local?'local':cur)+'-'+mini
 if(root.dataset.track!==key){
 root.dataset.track=key
 root.innerHTML='<div class="recordScene"><div class="miniDisc"><div class="miniCase">'+pic(cur)+'</div><div class="miniCD">'+pic(cur)+'</div></div><div class="miniTitle"><b>'+esc(title)+'</b><small>'+esc(artistName)+'</small></div></div><div class="transport"><div class="miniLine"><span id="miniTime"></span><input type="range" min="0" step="0.1" id="miniSeek" aria-label="Перемотка"><span id="miniEnd"></span></div><div class="miniBtns">'+I(mini?'full':'mini','mini',mini?'Развернуть':'Мини-плеер')+'<button data-act="miniLike" id="popHeart" title="Нравится"></button>'+I('prev','prev','Предыдущий трек')+'<button id="popPlay" data-act="toggle" title="Пуск / пауза"></button>'+I('next','next','Следующий трек')+I('queue','queue','Очередь')+'<div class="popAudio"><button id="popSpeaker" title="Звук"></button><div class="levelFly"><input type="range" min="0" max="100" id="popLevel" aria-label="Громкость"></div></div></div></div>'
 $('miniSeek').oninput=e=>$('seek').oninput(e)
 $('popSpeaker').onclick=()=>$('mute').onclick()
 $('popLevel').oninput=e=>{$('volume').value=e.target.value;volume()}
 }
 $('popHeart').innerHTML=icon('heart',liked.has(cur));$('popHeart').disabled=local;$('popHeart').style.color=liked.has(cur)?'#fc3664':''; $('popPlay').innerHTML=icon(playing?'pause':'play')
 $('popLevel').value=$('volume').value
 $('popSpeaker').innerHTML=icon(audio.volume?'mute':'silent')
 syncClock()
}

function moveMini(){
 const grip=modal.querySelector?.('.heading');if(!grip)return
 syncClock()
 grip.onpointerdown=e=>{
 if(e.target.closest('button'))return
 const r=modal.getBoundingClientRect();const dx=e.clientX-r.left,dy=e.clientY-r.top
 grip.setPointerCapture(e.pointerId)
 grip.onpointermove=v=>{modal.style.margin='0';modal.style.inset=Math.max(0,Math.min(innerHeight-r.height,v.clientY-dy))+'px auto auto '+Math.max(0,Math.min(innerWidth-r.width,v.clientX-dx))+'px'}
 grip.onlostpointercapture=()=>grip.onpointermove=null
 }
}

let skin=0;paths.down='M7 3v11H3V3h4zm0 10 5 7q2 3 3-1l-1-5h5q3 0 2-4l-2-5q-.5-2-3-2H7';const groupNames=['Оформление','Оформление','Сервисы и сеть','Горячие клавиши','О приложении','Медиатека','Звук и плеер','Приватность']
const groupIcons=['paint','paint','shield','keys','disc','layers','tune','person']
function syncNetwork(){
 for(const id of ['dpiSwitch','networkPref'])$(id)?.setAttribute?.('aria-checked',String(network))
 if($('netState'))$('netState').textContent=network?'Включён в макете':'Выключен'
}
function settings(n=1){
 n=n||1;capture=-1
 const dark=document.body.classList.contains('dark')
 const entry=(title,desc,control)=>'<div class="prefRow"><div><b>'+title+'</b>'+(desc?'<small>'+desc+'</small>':'')+'</div>'+control+'</div>'
 const group=(title,rows)=>'<h3>'+title+'</h3><div class="prefBlock">'+rows+'</div>'
 const toggle=(i,title,detail)=>entry(title,detail,'<button role="switch" aria-label="'+title+'" aria-checked="'+mods.has(i)+'" data-act="mod:'+i+'"><i class="toggle"></i></button>')
 const link=(a,label)=>B(a,label+icon('right'),'prefLink')
 const tab=i=>B('settings:'+i,icon(groupIcons[i])+groupNames[i],i===n?'currentPref':'')
 const menu='<h2>Настройки</h2><div class="prefTabs"><small>Интерфейс</small>'+[1,6,5].map(tab).join('')+'<small>Подключение</small>'+[2,7].map(tab).join('')+'<small>Управление</small>'+[3,4].map(tab).join('')+'</div><div class="build">volna　/　0.3.2b</div>'
 const themes=['Обсидиан','Жемчуг','Сосны','Плёнка'].map((t,i)=>B('theme:'+i,'<span class="preview">'+pic([4,3,7,10][i])+pic([0,2,1,8][i])+pic([1,5,3,4][i])+'</span><b>'+t+'</b><em></em>','themeCard theme'+i+(skin===i?' picked':''))).join('')
 const colors=['#637fff','#ac82fc','#25bd9a','#fb6391'].map((c,i)=>'<button data-act="color:'+i+'" title="'+['Кобальт','Лаванда','Мята','Роза'][i]+'" style="background:'+c+'" class="'+(accent===i?'picked':'')+'"></button>').join('')
 let body=''
 if(n===1)body='<div class="themes">'+themes+'</div>'+group('Цвет и движение',entry('Акцент',accent===-1?'Из текущей обложки':['Кобальт','Лаванда','Мята','Роза'][accent],'<div class="swatches"><button data-act="autoColor" title="Из обложки" class="auto '+(accent===-1?'picked':'')+'"></button>'+colors+'</div>')+entry('Переходы','',P('speedUI',['Кино','Медленно','Выкл.'],paceIndex)))+group('Детали',toggle(0,'Подсветка плеера','Мягкое свечение в цвет обложки')+toggle(4,'Просторный текст','Увеличить расстояние между буквами'))
 if(n===2)body=group('Музыкальные сервисы',services.map((t,i)=>entry('<i class="serviceDot" style="background:'+['#ffb900','#1ed760','#ff5500'][i]+'"></i>'+t,demoAccounts.has(i)?'Подключено в макете':'Нет подключения',B('connect:'+i,demoAccounts.has(i)?'Отключить':'Подключить','prefLink'))).join(''))+group('Сеть',entry('Обход DPI','<span id="netState">'+(network?'Включён в макете':'Выключен')+'</span>','<button id="networkPref" aria-label="Обход DPI" role="switch" data-act="network" aria-checked="'+network+'"><i class="toggle"></i></button>'))+'<p>Переключатель связан с боковой панелью. Сетевые настройки компьютера остаются прежними.</p>'
 if(n===3)body=group('Воспроизведение',keys.map((k,i)=>entry(['Пуск и пауза','Предыдущий трек','Следующий трек'][i],'',B('key:'+i,({Space:'Пробел',ArrowLeft:'←',ArrowRight:'→'})[k]||esc(k),'keycap'))).join(''))+'<p>Нажми на клавишу и введи другую. Esc отменяет назначение. Сочетания действуют только в этом окне.</p>'+B('resetKeys','Вернуть по умолчанию','prefLink')
 if(n===4)body='<div class="aboutMark">volna <sup>06А</sup><small>Дизайн-макет · v0.3.2b</small></div>'+group('Поддержка',entry('Обновления','Демонстрационный режим',link('version','Проверить'))+entry('Сообщить о проблеме','',link('bug','Открыть')))
 if(n===5)body=group('Каталог',toggle(2,'Доступность релизов','Показывать скрытые треки и альбомы')+toggle(3,'Фильтр ИИ','Скрывать музыку, созданную ИИ')+entry('Скрытые треки','В списке · '+hiddenSongs.size,B('resetHidden','Вернуть все','prefLink')))+group('Работа с треками',toggle(6,'Сохранение обложек','Показывать действие в меню трека')+toggle(7,'Быстрое копирование','Копировать название и исполнителя'))
 if(n===6)body=group('Воспроизведение',entry('Эквалайзер',presets[activePreset]||'Вручную',link('eq','Настроить'))+entry('Локальный файл','Выбрать трек с компьютера',link('file','Выбрать')))+group('Информация о треке',toggle(1,'Инспектор трека','Показывать сведения о записи')+toggle(8,'Короткие названия','Скрывать дополнительные пометки'))
 if(n===7)body=group('Активность',toggle(5,'Время прослушивания','Показывать статистику в боковой панели')+toggle(9,'Статус в Discord','Показывать текущий трек друзьям'))+group('Профиль',entry('Volna ID','Демонстрационная учётная запись',link('profile','Открыть')))
 const pane='<div class="prefTitle">'+icon(groupIcons[n])+'<h2>'+groupNames[n]+'</h2></div>'+body+'<small class="note">Изменения сохраняются до перезагрузки макета.</small>'
 const same=modal.open&&modal.className==='prefs'&&$('prefBody')
 if(!same){popup('Настройки','<div class="prefNav" id="prefNav"></div><div id="prefBody"></div>');modal.className='prefs'}
 const bodyEl=$('prefBody'),keep=bodyEl.dataset.group===String(n)
 let y=keep?bodyEl.scrollTop:0
 $('prefNav').innerHTML=menu;bodyEl.innerHTML=pane;bodyEl.dataset.group=n;bodyEl.scrollTop=y
 if(!keep&&motion.ms&&bodyEl.animate)bodyEl.animate([{opacity:.25,transform:'translateX(10px)'},{opacity:1,transform:'none'}],{duration:245,easing:'ease-out'})
}


let accent=-1,network=false,guest=false
const filePicker=$('settings').onclick
$('settings').onclick=()=>settings()
$('now').onclick=null
$('queue').onclick=()=>drawer('Очередь · '+order.length,list(order.slice(order.indexOf(cur)).concat(order.slice(0,order.indexOf(cur)))))
$('more').onclick=()=>menu(cur)
$('repeat').onclick=()=>{repeatMode=(repeatMode+1)%3;loop=repeatMode===2;audio.loop=!!repeatMode;$('repeat').classList.toggle('chosen',!!repeatMode);$('repeat').title=['Повтор выключен','Повтор списка','Повтор трека'][repeatMode];$('repeat').innerHTML=icon('repeat')+(loop?'¹':'')}
$('query').onkeydown=e=>{if(e.key==='Enter'&&e.target.value.trim()){recentQueries=[...new Set([e.target.value.trim(),...recentQueries])].slice(0,8);render()}}
function jamView(n=0){drawer('Volna Jam','<small>Демо-комната на этом устройстве</small>'+(room?field('Код комнаты',esc(room))+P('jamtab',['Очередь','Чат','Участники'],n)+(n===0?list(jam)+B('emptyJam','Очистить очередь','row')+B('jamAdd:'+cur,'+ Текущий трек','row'):n===1?messages.map(m=>'<p>'+esc(m)+'</p>').join('')+'<input id="msg" placeholder="Сообщение">'+B('msg','Добавить в чат','row'):'<p>Вы · Хост</p>'+check('guest','Гости могут управлять плеером',guest)+B('invite','Позвать друзей','row'))+B('leave','Покинуть Jam','row'):B('create','Создать Jam','row')+'<input id="code" maxlength="12" placeholder="Код комнаты">'+B('join','Войти по коду','row')))}
$('jam').onclick=()=>jamView()
function notice(t){popup(t,'<p>Это предпросмотр интерфейса. Подключение к сервисам и отправка данных отключены.</p>')}
function playSet(ids){if(!ids.length)return;modal.close();order=[...new Set(ids)];song(order[0])}
function action(a,n=0,j=0,target){if(a==='miniLike'){$('like').onclick();return}
switch(a){
case 'flow':if(motion.ms)$('shake').querySelector?.('svg')?.animate?.([{transform:'rotate(0)'},{transform:'rotate(360deg)'}],{duration:630,easing:'ease-out'});flow(true);break
case 'source':if(sourceSet.has(n)){if(sourceSet.size===1)return;sourceSet.delete(n)}else sourceSet.add(n);sources();flow();break
case 'refresh':offset=(offset+1)%11;render();break
case 'search':go(1);break
case 'alerts':drawer('Уведомления','<p>Новых уведомлений нет</p>');break
case 'profile':popup('Профиль · Volna ID','<p>Демо-профиль · '+liked.size+' понравившихся треков</p>'+B('ach','Мои бейджи','row')+B('accounts','Аккаунты и сеть','row')+B('jamtab','Volna Jam','row'));break
case 'bug':popup('Сообщить о проблеме','<textarea rows="5" placeholder="Что произошло?"></textarea><p>Черновик макета. Отправка отключена.</p>');break
case 'accounts':case 'dpi':settings(2);break
case 'connect':toggleSet(demoAccounts,n);settings(2);break
case 'network':network=!network;syncNetwork();break
case 'speedUI':paceIndex=n; motion.ms=[1050,1550,0][n];$('pace').textContent=['Кино · 1×','Медленно','Без движения'][n];document.body.classList.toggle('quiet',!motion.ms);if(!motion.ms)fan();settings(1);break
case 'autoColor':accent=-1;document.body.style.removeProperty('--a');settings(1);break
case 'version':notice('Проверка обновлений');break
case 'mod':toggleSet(mods,n);document.body.classList.toggle('glow',mods.has(0));document.body.classList.toggle('wide',mods.has(4));stats();if(target?.setAttribute)target.setAttribute('aria-checked',mods.has(n));document.body.classList.toggle('showStats',mods.has(5));break
case 'resetHidden':hiddenSongs.clear();settings(5);break
case 'theme':switchSkin(n,target);break
case 'color':accent=n;document.body.style.setProperty('--a',['#637fff','#ac82fc','#25bd9a','#fb6391'][n]);settings(1);break
case 'settings':settings(n);break
case 'key':capture=n;target.textContent='Нажми клавишу';break
case 'resetKeys':keys=['Space','ArrowLeft','ArrowRight'];settings(3);break
case 'file':filePicker();{let input=$('file'),error=$('error');input.onchange=wrapPicker(input.onchange);popup('Аудиофайл','<p>Выбери файл с компьютера для прослушивания. Он останется на устройстве.</p>');modal.append(input,error)}break
case 'eq':eq();break
case 'kind':kind=n;closeHints();render();break
case 'eqPower':enabled=!enabled;sound();eq();break
case 'preset':activePreset=n;gains=[...values[n]];sound();eq();break
case 'quality':quality=n;qualityLabel();eq();break
case 'speed':speed=n;rate=[1,.85,.78,1.2][n];echo=[0,.42,.58,.08][n];sound();eq();break
case 'full':case 'mini':case 'drain':stage(a);break
case 'toggle':toggle();break
case 'prev':step(-1);break
case 'next':step(1);break
case 'queue':$('queue').onclick();break
case 'lyrics':drawer('Текст песни','<p>'+tracks[cur][0]+' · '+tracks[cur][1]+'</p>Для этого демотрека текст недоступен.');break
case 'label':showSource=!showSource;update();break
case 'tool':action(['eq','mini','lyrics','drain','queue'][n]);break
case 'query':$('query').value=recentQueries[n];render();break
case 'filter':searchType=n;render();break
case 'clear':recentQueries=[];render();break
case 'artist':artist(tracks[n][1]);break
case 'pin':toggleArray(pins,n);pinned();artist(tracks[n][0]);break
case 'album':collection(tracks[n][0]+' · '+tracks[n][1],all.filter(i=>tracks[i][1]===tracks[n][1]));break
case 'song':modal.close();if(n===cur&&!local)toggle();else song(n);break
case 'heart':hiddenSongs.delete(n);toggleSet(liked,n);update();if(page===2)render();target.style.color=liked.has(n)?'#fc577b':'inherit';break
case 'options':miniMenu(n,target);break
case 'item':
if([0,1,3].includes(j))notice(['Скачать трек','Скачать обложку','','Поделиться ссылкой'][j])
if(j===2){let t=tracks[n].slice(0,2).join(' — ');navigator.clipboard?.writeText(t).then(()=>target.textContent='Скопировано').catch(()=>popup('Название',t))}
if(j===4)popup('Другой источник аудио',services.map((s,i)=>B('setsrc:'+n+':'+i,s+(src(n)===i?' ✓':''),'row')).join(''))
if(j===5||j===6){if(n!==cur)song(n);stage(j===6?'zen':'full')}
if(j===7){modal.close();rejectTrack(n)}
if(j===8)action('album',n);if(j===9)action('add',n);if(j===10)action('jamAdd',n);break
case 'setsrc':sourceOverride[n]=j;modal.close();update();break
case 'ach':modal.close();go(6);break
case 'likes':go(3);break
case 'spotify':go(7);break
case 'sc':collection('Лайки SoundCloud',[...sc]);break
case 'collection':collection(tracks[14+(n%3+Math.floor(n/3))%3][0],all.slice(n,n+5));break
case 'new':popup('Новый плейлист','<input id="pl" maxlength="45" placeholder="Название">'+B('make:'+n+':'+j,'Создать','row'));break
case 'make':if($('pl').value.trim()){saved.push({name:$('pl').value.trim(),ids:j?[n]:[]});modal.close();go(2)}break
case 'add':popup('Добавить трек',saved.map((p,i)=>B('insert:'+n+':'+i,esc(p.name),'row')).join('')+B('new:'+n+':1','+ Новый плейлист','row')+B('jamAdd:'+n,'+ Jam','row'));break
case 'insert':if(!saved[j].ids.includes(n))saved[j].ids.push(n);modal.close();render();break
case 'saved':collection(saved[n].name,saved[n].ids);break
case 'start':playSet(currentList);break
case 'mixup':playSet([...currentList].sort(()=>Math.random()-.5));break
case 'save':saved.push({name:currentTitle,ids:[...currentList]});modal.close();go(2);break
case 'community':tab=n;render();break
case 'friend':toggleSet(friends,n);render();break
case 'person':popup(tracks[n][0],B('dm','Написать в ЛС','pill')+H('Лайкнутые треки')+list(all.slice(n-11,n-7)));break
case 'dm':popup('Личное сообщение','<textarea placeholder="Черновик"></textarea><small>Без отправки</small>');break
case 'category':group=n;render();break
case 'badge':toggleSet(badges,n);render();break
case 'clearBadges':badges.clear();render();break
case 'create':room='VOLNA';jamView();break
case 'join':room=$('code').value.trim();jamView();break
case 'jamtab':jamView(n);break
case 'jamAdd':room=room||'VOLNA';jam.push(n);jamView();break
case 'emptyJam':jam=[];jamView();break
case 'msg':if($('msg').value.trim())messages.push($('msg').value.trim());jamView(1);break
case 'guest':guest=!guest;break
case 'invite':notice('Позвать друзей');break
case 'leave':room='';messages=[];jam=[];modal.close();break
}}
function wrapPicker(fn){return e=>{sound();fn(e);audio.addEventListener('loadedmetadata',sound,{once:true})}}
function toggleSet(s,n){if(s.has(n))s.delete(n);else s.add(n)}
function toggleArray(s,n){if(s.includes(n))s.splice(s.indexOf(n),1);else s.push(n)}
document.addEventListener('click',e=>{let b=e.target.closest('[data-act]');if(!b)return;let [a,n,j]=b.dataset.act.split(':');action(a,Number(n||0),Number(j||0),b)})
document.onkeydown=e=>{if(e.target.matches('input,textarea,select')||e.repeat)return;if(capture>=0&&modal.open){e.preventDefault();if(e.code!=='Escape'&&!keys.includes(e.code))keys[capture]=e.code;settings(3);return}if(e.ctrlKey&&e.shiftKey&&e.code==='KeyB'){e.preventDefault();stage('drain');return}if(modal.open||e.altKey||e.ctrlKey||e.metaKey)return;let n=keys.indexOf(e.code);if(n>=0){e.preventDefault();action(['toggle','prev','next'][n])}}
modal.onclose=()=>{if(!modal.open)capture=-1}
function stats(){$('stats').textContent=mods.has(5)?'Сегодня · '+fmt(mins):''}
setInterval(()=>{if(playing){mins++;stats()}},1000)
pinned();volume();render();update()

const oldRender=render,oldUpdate=update
let look=1
function shelf(){
$('shelf').innerHTML='<div class="sCaption">МОЯ ПОЛКА '+I('new','plus','Создать плейлист')+'</div>'+saved.map((p,i)=>B('saved:'+i,pic(p.ids[0]??14)+'<span>'+esc(p.name)+'<small>'+p.ids.length+' треков</small></span>')).join('')+[14,15,16].map((n,i)=>B('collection:'+i,pic(n)+'<span>'+tracks[n][0]+'<small>'+services[i]+'</small></span>')).join('')
}
function edition(){
$('edition').hidden=page!==0
$('edition').innerHTML=page?'':look===3?'<div class="heading flex"><h2>Следом</h2>'+I('queue','queue','Вся очередь')+'</div>'+list(order.slice(order.indexOf(cur)+1).concat(order.slice(0,order.indexOf(cur))).slice(0,6)):''
$('discArt').style.cssText=art(cur)
$('onAir').innerHTML=local?'Мой файл':info(cur)
$('hero').classList.toggle('isHome',page===0)
}
$('hero').insertAdjacentHTML('beforeend','<div id="discZone"><button id="discArt" data-act="toggle" title="Пуск / пауза"></button><button id="onAir" data-act="full"></button></div>')
$('historyBtns').insertAdjacentHTML('afterend','<div id="quick">'+B('home','Главная')+B('library','Коллекция')+B('friends','Сообщество')+'</div>')
$('account').insertAdjacentHTML('beforebegin','<div id="dock"><button id="dpiSwitch" data-act="network" role="switch" aria-checked="false" title="Обход DPI · демонстрация">'+icon('shield')+'<span>Обход DPI</span><i class="toggle"></i></button><div id="sideLinks">'+I('profile','person','Профиль')+I('ach','cup','Достижения')+I('settings','settings','Настройки')+'</div></div>')
$('more').onclick=()=>{menu(cur);modal.insertAdjacentHTML('beforeend',B('profile','Volna ID','row')+B('settings','Настройки','row')+B('friends','Сообщество','row')+B('ach','Достижения','row')+B('spotify','Spotify Лайки','row')+B('bug','Сообщить о проблеме','row'))}
render=function(){oldRender();shelf();edition()}
update=function(){oldUpdate();edition()}
const origAction=action
action=function(a,...rest){if(['home','library','friends'].includes(a)){modal.close();go({home:0,library:2,friends:5}[a]);return}origAction(a,...rest)}
document.querySelectorAll('#looks button').forEach(b=>b.onclick=()=>{document.body.dataset.orbit=b.dataset.lookid;if(page)go(0)})
const action2=action
action=function(a,n,...rest){if(a==='mood'){mode=n;modal.close();flow();return}if(a==='flow')modal.close();action2(a,n,...rest)}
render();edition()
$('more').onclick=()=>{menu(cur);modal.insertAdjacentHTML('beforeend',B('profile','Volna ID','row')+B('settings','Настройки','row')+B('alerts','Уведомления','row')+B('friends','Сообщество','row')+B('ach','Достижения','row')+B('spotify','Spotify Лайки','row')+B('bug','Сообщить о проблеме','row'))}
const firstEdition=edition
let previous=''
edition=function(){

if(page)return
let state=[cur,look,local,src(cur),order.join()].join('-')
if(state===previous)return
previous=state
let palette=['#334aff','#a3cc3b','#b184ff','#9296aa','#fa442a','#dfad54','#548eff','#36cabb','#e15a76','#a2a292','#ff7138']
wash(palette[cur])
let name=local?'Мой файл':tracks[cur][0]
$('showcase').innerHTML='<strong class="'+(name.length>8?'longTitle':'')+'">'+esc(name)+'</strong><div class="byline">'+(local?'С компьютера':B('artist:'+cur,esc(tracks[cur][1])))+'</div>'
}
let orbitSwipe=null
$('fan').onpointerdown=e=>{orbitSwipe=e.clientX}
$('fan').onpointerup=e=>{
if(orbitSwipe===null)return
let delta=e.clientX-orbitSwipe;orbitSwipe=null
if(Math.abs(delta)<40)return
step(delta<0?1:-1)
const block=e=>{e.preventDefault();e.stopPropagation()}
$('fan').addEventListener('click',block,{once:true,capture:true})
setTimeout(()=>$('fan').removeEventListener('click',block,true),350)
}
$('fan').onpointercancel=()=>orbitSwipe=null
edition()


let paceIndex=0
$('pace').onclick=()=>{
 paceIndex=(paceIndex+1)%3
 motion.ms=[1050,1550,0][paceIndex]
 $('pace').textContent=['Кино · 1×','Медленно','Без движения'][paceIndex]
 document.body.classList.toggle('quiet',!motion.ms)
 if(!motion.ms)fan()
}

function wash(color){
 if(painted===color)return
 painted=color
 document.body.style.setProperty('--beam',color)
 washIndex=1-washIndex
 const f=$('fog'+washIndex)
 f.style.background='radial-gradient(ellipse at 68% 78%,'+color+'74,transparent 58%)'
 f.style.opacity='var(--power)';$('fog'+(1-washIndex)).style.opacity=0
}
function artistList(){
 $('artists').innerHTML=pins.map(n=>{
 const name=tracks[n][0],songs=all.filter(i=>tracks[i][1]===name)
 return '<div class="person"><button data-artist="'+n+'" title="'+name+'">'+pic(n)+'<span>'+name+'<small>'+songs.length+' в коллекции</small></span></button>'+I('song:'+songs[0],'play','Слушать · '+name)+'</div>'
 }).join('')||B('search','Найти артиста')
}
var floatMenu
function dismiss(){
 if(!floatMenu)return
 const old=floatMenu;floatMenu=null;old.style.pointerEvents='none'
 if(motion.ms&&old.animate)old.animate([{opacity:1,transform:'none'},{opacity:0,transform:'translateY(5px) scale(.96)'}],{duration:135,fill:'forwards'}).onfinish=()=>old.remove()
 else old.remove()
}
function miniMenu(n,anchor){
 if(floatMenu?.anchor===anchor){dismiss();return}
 dismiss()
 let box=document.createElement('div')
 floatMenu=box;box.anchor=anchor;box.className='popover'
 box.innerHTML=(anchor===$('more')?B('eq',icon('tune')+'Эквалайзер')+B('mini',icon('mini')+'Мини-плеер')+B('full',icon('disc')+'На весь экран')+B('lyrics',icon('lyrics')+'Текст песни')+'<hr>':'')+B('artist:'+n,icon('users')+'К артисту')+B('album:'+n,icon('layers')+'К альбому')+B('add:'+n,icon('plus')+'В плейлист')+B('jamAdd:'+n,icon('queue')+'В Jam')+(anchor!==$('more')?B('item:'+n+':7',icon('close')+'Не нравится'):'')
 ;(modal.open?modal:document.body).append(box)
 if(box.showPopover){box.popover='manual';box.showPopover()}
 const r=anchor.getBoundingClientRect(),width=box.offsetWidth,height=box.offsetHeight,up=r.top>height+14
 box.style.left=Math.max(8,Math.min(innerWidth-width-8,r.right-width))+'px'
 box.style.top=Math.max(8,Math.min(innerHeight-height-8,up?r.top-height-9:r.bottom+9))+'px'
 box.style.transformOrigin=up?'bottom right':'top right'
 if(motion.ms)box.animate([{opacity:0,transform:'translateY('+(up?9:-9)+'px) scale(.89)'},{opacity:1,transform:'none'}],{duration:235,easing:'cubic-bezier(.15,.83,.3,1)'})
 box.onclick=()=>queueMicrotask(dismiss)
}
$('more').onclick=()=>miniMenu(cur,$('more'))
document.addEventListener('pointerdown',e=>{if(floatMenu&&!floatMenu.contains(e.target)&&!floatMenu.anchor.contains(e.target))dismiss()},true)
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&floatMenu){e.preventDefault();e.stopImmediatePropagation();dismiss()}},true)
window.addEventListener?.('resize',dismiss)
document.addEventListener('scroll',e=>{if(floatMenu&&e.target!==floatMenu)dismiss()},true)
let activeWipe,undoTimer,undoState,hints=[],cursor=-1
function switchSkin(n,target){
 if(n===skin)return
 const rect=target?.getBoundingClientRect?.()
 const apply=()=>{skin=n;document.body.dataset.skin=n;document.body.classList.toggle('dark',n!==1);settings(1)}
 activeWipe?.skipTransition?.()
 if(!motion.ms||!document.startViewTransition){
 apply()
 if(motion.ms&&modal.animate)modal.animate([{opacity:.55},{opacity:1}],{duration:310})
 return
 }
 const x=rect?rect.left+rect.width/2:innerWidth/2,y=rect?rect.top+rect.height/2:innerHeight/2
 document.documentElement.style.setProperty('--origin',x+'px '+y+'px')
 activeWipe=document.startViewTransition(apply)
 activeWipe.ready.catch(()=>{})
}
function rejectTrack(n){
 if(local&&n===cur)return
 if(hiddenSongs.has(n)){hiddenSongs.delete(n);update();return}
 clearTimeout(undoTimer)
 const snapshot={n,order:[...order],liked:liked.has(n),mode}
 undoState=snapshot
 hiddenSongs.add(n);liked.delete(n)
 const left=order.filter(i=>!hiddenSongs.has(i))
 if(n===cur){
 const after=order.slice(order.indexOf(n)+1).find(i=>!hiddenSongs.has(i))
 if(left.length){order=left;song(after??left[0])}
 else{playing=false;update()}
 }else{if(left.length)order=left;update()}
 $('undoBar').innerHTML='<span>«'+esc(tracks[n][0])+'» скрыт из волны</span><button id="undo">Отменить</button>'
 $('undoBar').hidden=false
 $('undo').onclick=()=>{clearTimeout(undoTimer);hiddenSongs.delete(n);if(snapshot.liked)liked.add(n);if(mode===snapshot.mode&&snapshot.order.includes(cur))order=snapshot.order;update();$('undoBar').hidden=true}
 undoTimer=setTimeout(()=>{$('undoBar').hidden=true},4800)
}
$('dislike').onclick=()=>rejectTrack(cur)
function closeHints(){
 $('hintBox').hidden=true;$('query').setAttribute?.('aria-expanded','false');$('query').removeAttribute?.('aria-activedescendant')
}
function remember(q){if(q)recentQueries=[...new Set([q,...recentQueries])].slice(0,8)}
function matches(q){
 const norm=s=>s.toLowerCase().replaceAll('ё','е').trim()
 const term=norm(q)
 if(!term)return [...recentQueries.slice(0,3).map(t=>({type:'history',text:t})),...(played.length?played:[0,7,8]).slice(0,3).map(n=>({type:'track',n}))]
 let rank=s=>norm(s).startsWith(term)?0:1
 let artists=[...new Set(all.map(n=>tracks[n][1]))].filter(t=>norm(t).includes(term)).slice(0,2).map(text=>({type:'artist',text,n:all.find(n=>tracks[n][1]===text)}))
 let songs=all.filter(n=>norm(tracks[n].slice(0,2).join(' ')).includes(term)).sort((a,b)=>rank(tracks[a][0])-rank(tracks[b][0])).slice(0,4).map(n=>({type:'track',n}))
 let mixes=[14,15,16].filter(n=>norm(tracks[n][0]).includes(term)).map(n=>({type:'mix',n}))
 return [...songs,...artists,...mixes].slice(0,6)
}
function showHints(){
 const q=$('query').value.trim(),box=$('hintBox'),r=$('find').getBoundingClientRect()
 hints=matches(q);cursor=-1
 const options=hints.map(({type,n,text},i)=>{
 let content=type==='history'?icon('search')+esc(text):pic(n)+(type==='track'?info(n):'<span><b>'+esc(text||tracks[n][0])+'</b><small>'+(type==='artist'?'Исполнитель':'Подборка')+'</small></span>')
 return '<button type="button" tabindex="-1" role="option" aria-selected="false" id="hint'+i+'" data-hint="'+i+'">'+content+'<span class="push">'+icon(type==='track'?'play':'right')+'</span></button>'
 }).join('')
 box.innerHTML='<small>'+(q?'Быстрый поиск':'Недавнее')+'</small>'+options+(q?'<button data-hint="-1">'+icon('search')+'Все результаты</button>':'')
 box.style.left=Math.max(8,Math.min(innerWidth-Math.min(440,innerWidth-16)-8,r.left))+'px'
 box.style.top=r.bottom+8+'px';box.hidden=false
 $('query').setAttribute('aria-expanded','true')
}
function pick(i){
 const item=hints[i],q=$('query').value.trim()
 closeHints()
 if(!item||item.type==='history'){let term=item?.text||q;remember(term);$('query').value=term;go(1);closeHints();return}
 remember(q||item.text||tracks[item.n][0]);$('query').blur()
 if(item.type==='artist')artist(item.text)
 else if(item.type==='mix')collection(tracks[item.n][0],mix(item.n-14))
 else song(item.n)
}
$('query').oninput=()=>{closeHints();if(page!==1)go(1);else{$('content').innerHTML=wrap(search());window.scrollTo(0,0)}}; $('query').onfocus=()=>{if(page!==1)showHints()};$('query').onclick=()=>{if(page!==1)showHints()}
$('query').onkeydown=e=>{
 if(e.isComposing)return
 if(e.key==='Escape'){closeHints();$('query').blur();return}
 if(e.key==='Enter'){e.preventDefault();if(!$('hintBox').hidden&&cursor>=0)pick(cursor);else{remember($('query').value.trim());closeHints();go(1)}return}
 if(!['ArrowDown','ArrowUp'].includes(e.key))return
 e.preventDefault();if($('hintBox').hidden)showHints()
 if(!hints.length)return
 cursor=cursor<0?(e.key==='ArrowDown'?0:hints.length-1):(cursor+(e.key==='ArrowDown'?1:-1)+hints.length)%hints.length
 hints.forEach((v,i)=>$('hint'+i).setAttribute('aria-selected',String(i===cursor)))
 $('query').setAttribute('aria-activedescendant','hint'+cursor);$('hint'+cursor).scrollIntoView({block:'nearest'})
}
$('hintBox').onmousedown=e=>e.preventDefault()
$('hintBox').onclick=e=>{let b=e.target.closest('[data-hint]');if(b)pick(+b.dataset.hint)}
document.addEventListener('pointerdown',e=>{if(!e.target.closest('#find,#hintBox'))closeHints()})
document.addEventListener('focusin',e=>{if(!e.target.closest('#find,#hintBox'))closeHints()})
window.addEventListener?.('resize',closeHints)
window.addEventListener?.('scroll',closeHints)


// ── Volna Tauri Desktop Bridge (100% Live Data, Zero Demo Stubs) ──
window.__airData = window.__airData || {
  recent: [], chart: [], likesYm: [], likesSp: [], likesSc: [],
  playlists: [], pinnedArtists: [], queue: [], jamMembers: [], user: null, currentTrack: null
};
window.__airSearchResults = window.__airSearchResults || { q: '', list: [] };
window.__airLists = window.__airLists || {};

function __airArtistStr(t){
  if(!t) return '';
  if(Array.isArray(t.artists) && t.artists.length) return t.artists.map(a=>a.name).filter(Boolean).join(', ');
  return t.artist || 'Исполнитель';
}
function __airSrcShort(s){
  const v = String(s||'').toLowerCase();
  return v === 'yandex' ? 'ЯМ' : v === 'spotify' ? 'SP' : v === 'soundcloud' ? 'SC' : 'VLN';
}
function __airRenderTrackRows(list, ctxKey){
  window.__airLists[ctxKey] = list || [];
  if(!list || !list.length) return '<p class="muted">Здесь пока пусто</p>';
  const curId = window.__airData.currentTrack?.id;
  return list.map((t, i) => {
    const cov = t.cover_url ? 'background-image:url("'+esc(t.cover_url)+'");background-size:cover;background-position:center' : art(i % 11);
    const active = curId && curId === t.id;
    return '<div class="row flex '+(active?'active':'')+'" data-real-ctx="'+ctxKey+'" data-real-idx="'+i+'">'
      + '<button class="flex" style="flex:1;min-width:0;gap:10px;text-align:left" onclick="window.__volnaBridge?.playTrack(window.__airLists[\''+ctxKey+'\']['+i+'], window.__airLists[\''+ctxKey+'\'], '+i+')">'
      + '<i style="'+cov+'"></i><span><b>'+esc(t.title||'Без названия')+'</b><small>'+esc(__airArtistStr(t))+'</small></span></button>'
      + '<small>'+__airSrcShort(t.source)+'</small>'
      + '</div>';
  }).join('');
}
function __airRenderTrackTiles(list, ctxKey){
  window.__airLists[ctxKey] = list || [];
  if(!list || !list.length) return '<p class="muted">Здесь пока пусто</p>';
  return '<div class="cards">' + list.map((t, i) => {
    const cov = t.cover_url ? 'background-image:url("'+esc(t.cover_url)+'");background-size:cover;background-position:center' : art(i % 11);
    return '<button class="tile" onclick="window.__volnaBridge?.playTrack(window.__airLists[\''+ctxKey+'\']['+i+'], window.__airLists[\''+ctxKey+'\'], '+i+')">'
      + '<i style="'+cov+'"></i><span><b>'+esc(t.title||'Без названия')+'</b><small>'+esc(__airArtistStr(t))+'</small></span></button>';
  }).join('') + '</div>';
}

window.__airSyncSearch = function(q, merged){
  window.__airSearchResults = { q, list: merged || [] };
  if(page === 1) render();
};

window.__airSyncState = function(st){
  if(!st) return;
  const d = window.__airData;
  if(Array.isArray(st.recent)) d.recent = st.recent;
  if(Array.isArray(st.chart)) d.chart = st.chart;
  if(Array.isArray(st.likesYm)) d.likesYm = st.likesYm;
  if(Array.isArray(st.likesSp)) d.likesSp = st.likesSp;
  if(Array.isArray(st.likesSc)) d.likesSc = st.likesSc;
  if(Array.isArray(st.playlists)) d.playlists = st.playlists;
  if(Array.isArray(st.pinnedArtists)) d.pinnedArtists = st.pinnedArtists;
  if(Array.isArray(st.queue)) d.queue = st.queue;
  if(Array.isArray(st.jamMembers)) d.jamMembers = st.jamMembers;
  if(st.user !== undefined) d.user = st.user;
  if(st.currentTrack !== undefined) d.currentTrack = st.currentTrack;

  if(Array.isArray(st.tracks) && st.tracks.length){
    window.__airRealTracks = st.tracks;
    tracks.length = 0; all.length = 0; liked.clear();
    st.tracks.forEach((t, i) => {
      tracks.push([t.title||'Трек', __airArtistStr(t), Math.round((t.duration_ms||180000)/150), 120, 140, 220]);
      all.push(i);
      if(t.__liked) liked.add(i);
    });
    order = [...all];
    // Rebuild cached 3D jewel-case DOM nodes so they display real cover_url images
    for(const s of motion.items.values()){ try{ s.anim?.cancel(); s.el?.remove(); }catch{} }
    motion.items.clear();
    motion.signature = '';
    if($('fan')) $('fan').innerHTML = '';
  }
  if(typeof st.curIdx === 'number' && st.curIdx >= 0 && st.curIdx < tracks.length) cur = st.curIdx;
  if(typeof st.playing === 'boolean') playing = st.playing;
  if(typeof st.shuffle === 'boolean'){ random = st.shuffle; $('shuffle')?.classList.toggle('chosen', random); }
  if(typeof st.repeat === 'string'){
    repeatMode = st.repeat === 'all' ? 1 : st.repeat === 'one' ? 2 : 0;
    loop = repeatMode === 2;
    $('repeat')?.classList.toggle('chosen', !!repeatMode);
    if($('repeat')) $('repeat').innerHTML = icon('repeat') + (loop ? '¹' : '');
  }
  if(typeof st.sec === 'number') sec = st.sec;
  if(typeof st.dur === 'number' && st.dur > 0) window.__airDur = st.dur;

  baseUpdate();
  document.querySelector('.air-root')?.classList.toggle('playing', playing);
  const ct = d.currentTrack;
  if(ct){
    const cov = ct.cover_url ? 'background-image:url("'+esc(ct.cover_url)+'");background-size:cover;background-position:center' : art(cur);
    const likedCur = !!ct.__liked;
    $('like').innerHTML = icon('heart', likedCur);
    $('like').style.color = likedCur ? '#fc3664' : '';
    $('now').innerHTML = B('full', '<i style="'+cov+'"></i>') + '<div>'
      + B('label', '<b>'+esc(ct.title||'Трек')+'</b><em class="badge">'+__airSrcShort(ct.source)+'</em>')
      + B('artist:'+cur, '<small>'+esc(__airArtistStr(ct))+'</small>') + '</div>';
    if($('showcase')){
      $('showcase').innerHTML = '<strong class="'+((ct.title||'').length>12?'longTitle':'')+'">'+esc(ct.title||'Моя волна')+'</strong><div class="byline">'+B('artist:'+cur, esc(__airArtistStr(ct)))+'</div>';
    }
  }
  // Jam avatars
  if($('people')){
    $('people').innerHTML = (d.jamMembers||[]).slice(0,4).map(m => {
      const av = m.avatar_url ? 'background-image:url("'+esc(m.avatar_url)+'");background-size:cover' : 'background:#3b49df';
      return '<i title="'+esc(m.name||'')+'" style="'+av+'"></i>';
    }).join('');
  }
  if(!st.skipRender) render();
};

window.art = function(n){
  const list = window.__airRealTracks;
  if(Array.isArray(list) && list[n] && list[n].cover_url){
    return 'background-image:url("' + list[n].cover_url.replace(/"/g,'') + '");background-size:cover;background-position:center';
  }
  return 'background:linear-gradient(135deg,#253370,#11131b)';
};
window.duration = function(){
  if(window.__airDur > 0) return window.__airDur;
  const ct = window.__airData?.currentTrack;
  if(ct && ct.duration_ms) return ct.duration_ms / 1000;
  const list = window.__airRealTracks;
  if(Array.isArray(list) && list[cur] && list[cur].duration_ms) return list[cur].duration_ms / 1000;
  return 180;
};

// Override pinned artists, shelf, and main views with live data
window.artistList = function(){
  const list = window.__airData?.pinnedArtists || [];
  if(!list.length){
    $('artists').innerHTML = '<p class="muted" style="font-size:12px;padding:4px 6px">Нет закреплённых артистов</p>';
    return;
  }
  $('artists').innerHTML = list.slice(0, 12).map((a, i) => {
    const cov = a.cover_url ? 'background-image:url("'+esc(a.cover_url)+'");background-size:cover;background-position:center' : art(i % 11);
    return '<div class="person"><button onclick="window.__volnaBridge?.startArtistWave(\''+esc(a.name).replace(/'/g,"\\'")+'\')" title="'+esc(a.name)+'"><i style="'+cov+'"></i><span>'+esc(a.name)+'<small>Волна по артисту</small></span></button></div>';
  }).join('');
};

window.shelf = function(){
  const pls = window.__airData?.playlists || [];
  window.__airPlaylists = pls;
  $('shelf').innerHTML = '<div class="sCaption">МОЯ ПОЛКА</div>' + (pls.slice(0, 12).map((p, i) => {
    const cov = p.cover_url ? 'background-image:url("'+esc(p.cover_url)+'");background-size:cover;background-position:center' : art(i % 11);
    const cnt = p.track_count ?? p.tracks?.length ?? 0;
    return '<button onclick="window.__volnaBridge?.openPlaylist(window.__airPlaylists['+i+'])"><i style="'+cov+'"></i><span>'+esc(p.title||p.name||'Плейлист')+'<small>'+cnt+' треков</small></span></button>';
  }).join('') || '<p class="muted" style="font-size:12px;padding:4px 8px">Плейлисты появятся после входа</p>');
};

window.render = function(){
  const d = window.__airData;
  $('hero').hidden = page !== 0;
  $('back').disabled = !idx;
  $('forward').disabled = idx === historyList.length - 1;
  document.querySelectorAll('nav button').forEach(el => el.classList.toggle('active', el.dataset.page === pages[page]));

  if(page === 0){
    const rec = d.recent.length ? d.recent.slice(0, 6) : (window.__airRealTracks || []).slice(0, 6);
    const ch = d.chart || [];
    $('content').innerHTML = wrap(
      '<div class="heading flex"><h2>Недавно слушали</h2><button class="push" onclick="window.__volnaBridge?.refreshAll()" title="Обновить">'+icon('refresh')+'</button></div>'
      + __airRenderTrackTiles(rec, 'recent')
      + H('Топ чарт')
      + '<div class="chart">' + __airRenderTrackRows(ch.slice(0, 12), 'chart') + '</div>'
    );
  } else if(page === 1){
    const q = $('query').value.trim();
    const res = window.__airSearchResults?.list || [];
    const filtered = searchType === 0 ? res : res.filter(t => String(t.source||'').toLowerCase() === ['','yandex','spotify','soundcloud'][searchType]);
    $('content').innerHTML = wrap(
      H('Поиск') + P('filter', ['Все', ...services], searchType)
      + (!q ? H('Недавно прослушанные') + __airRenderTrackRows(d.recent.slice(0, 10), 'search_rec')
            : (filtered.length ? H('Результаты: ' + esc(q)) + __airRenderTrackRows(filtered, 'search') : '<p class="muted">Ничего не найдено по запросу «'+esc(q)+'»</p>'))
    );
  } else if(page === 2){
    const pls = d.playlists || [];
    window.__airPlaylists = pls;
    $('content').innerHTML = wrap(
      H('Коллекция')
      + grid(
        panel('likes', 'Мне нравится', d.likesYm.length + ' · Яндекс Музыка', 'heart', '#fa417944')
        + panel('sc', 'Лайки SoundCloud', d.likesSc.length + ' · SoundCloud', 'disc', '#ff641855')
        + panel('spotify', 'Spotify Лайки', d.likesSp.length + ' · Spotify', 'layers', '#10cc6855')
      )
      + H('Плейлисты')
      + (pls.length ? '<div class="grid3">' + pls.map((p, i) => {
          const cov = p.cover_url ? 'background-image:url("'+esc(p.cover_url)+'");background-size:cover;background-position:center' : art(i % 11);
          return '<button class="panel" onclick="window.__volnaBridge?.openPlaylist(window.__airPlaylists['+i+'])"><i style="'+cov+'"></i><b>'+esc(p.title||p.name||'Плейлист')+'</b><small>'+(p.track_count ?? p.tracks?.length ?? 0)+' треков</small></button>';
        }).join('') + '</div>' : '<p class="muted">Плейлистов пока нет</p>')
    );
  } else if(page === 3){
    $('content').innerHTML = wrap(H('Мне нравится · Яндекс Музыка') + __airRenderTrackRows(d.likesYm, 'likes_ym'));
  } else if(page === 4){
    $('content').innerHTML = wrap(H('Очередь воспроизведения') + __airRenderTrackRows(d.queue, 'queue'));
  } else if(page === 7){
    $('content').innerHTML = wrap(H('Spotify Лайки') + __airRenderTrackRows(d.likesSp, 'likes_sp'));
  } else if(page === 8){
    $('content').innerHTML = wrap(H('Лайки SoundCloud') + __airRenderTrackRows(d.likesSc, 'likes_sc'));
  }
  window.artistList();
  window.shelf();
  edition();
};

// Hook playback & navigation into real Tauri player store
const _origSong = window.song;
window.song = function(n){
  if(window.__volnaBridge?.playIndex){ window.__volnaBridge.playIndex(n); return; }
  return _origSong(n);
};
window.toggle = function(){
  if(window.__volnaBridge?.togglePlay){ window.__volnaBridge.togglePlay(); return; }
};
$('play').onclick = $('listen').onclick = window.toggle;
$('next').onclick = () => window.__volnaBridge?.next?.();
$('prev').onclick = () => window.__volnaBridge?.prev?.();
$('like').onclick = () => window.__volnaBridge?.like?.();
$('dislike').onclick = () => window.__volnaBridge?.dislike?.();
$('shuffle').onclick = () => window.__volnaBridge?.toggleShuffle?.();
$('repeat').onclick = () => window.__volnaBridge?.cycleRepeat?.();
$('seek').oninput = (e) => { window.__volnaBridge?.seek?.(+e.target.value); };
$('volume').oninput = (e) => { volume(); window.__volnaBridge?.volume?.(+e.target.value / 100); };

const _origAction = window.action;
window.action = function(a, n, j, target){
  const b = window.__volnaBridge;
  if(b){
    if(a==='flow'){ b.loadWave?.(true); return; }
    if(a==='refresh'){ b.refreshAll?.(); return; }
    if(a==='settings' || a==='accounts' || a==='dpi'){ b.openSettings?.(); return; }
    if(a==='bug'){ b.openBug?.(); return; }
    if(a==='jam'){ b.openJam?.(); return; }
    if(a==='eq'){ b.openEq?.(); return; }
    if(a==='full' || a==='lyrics'){ b.openFullscreen?.(); return; }
    if(a==='mini'){ b.openMini?.(); return; }
    if(a==='queue'){ b.openQueue?.(); return; }
    if(a==='alerts'){ b.openNotifs?.(); return; }
    if(a==='drain'){ b.openStage?.(); return; }
    if(a==='ach'){ b.openAchievements?.(); return; }
    if(a==='profile'){ b.openCommunity?.(); return; }
    if(a==='sc'){ page = 8; render(); return; }
    if(a==='artist'){
      const ct = window.__airData?.currentTrack;
      if(ct) b.startArtistWave?.(__airArtistStr(ct));
      return;
    }
  }
  return _origAction(a, n, j, target);
};
$('jam').onclick = () => window.__volnaBridge?.openJam?.();
$('settings').onclick = () => window.__volnaBridge?.openSettings?.();
$('queue').onclick = () => window.__volnaBridge?.openQueue?.();
$('now').onclick = (e) => { e.stopPropagation(); window.__volnaBridge?.openFullscreen?.(); };

document.addEventListener('click', (e) => {
  const b = e.target.closest('button[data-page]');
  if(b){
    const p = b.dataset.page;
    if(p === 'Сообщество'){ e.stopImmediatePropagation(); window.__volnaBridge?.openCommunity?.(); return; }
    if(p === 'Достижения'){ e.stopImmediatePropagation(); window.__volnaBridge?.openAchievements?.(); return; }
  }
  const m = e.target.closest('button[data-mode]');
  if(m){
    const moodMap = ['default', 'energetic', 'calm', 'happy', 'sad'];
    window.__volnaBridge?.loadWave?.(true, moodMap[Number(m.dataset.mode || 0)] || 'default');
  }
}, true);

let _airSearchTimer = null;
$('query').oninput = () => {
  if(page !== 1) go(1);
  clearTimeout(_airSearchTimer);
  const q = $('query').value.trim();
  if(!q || !window.__volnaBridge?.search) return;
  _airSearchTimer = setTimeout(() => window.__volnaBridge.search(q), 320);
};
