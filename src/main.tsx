import React,{useState,useEffect,useCallback,useMemo} from 'react';
import { createRoot } from 'react-dom/client';
import { LayoutDashboard,AppWindow,FolderKanban,Gamepad2,Timer,ListTodo,CalendarDays,PanelsTopLeft,Settings2,Search,CalendarRange,ChevronDown,Radio,Pause,Play, Bell, X, Sparkles, Plus, FileUp, Target, Globe2 } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { call } from './api';
import { Dashboard } from './dashboard';
import { Applications,Projects,Gaming,Focus,Planner,CalendarPage,WebHistory,CustomDashboards,Settings } from './pages';
import { Dialog } from './dialogs';
import { presets,rangeFor,dateInput,stamp } from './range';
import type { Bootstrap,Overview,Preset,Row } from './types';
import './style.css';

const navigation:[string,LucideIcon][]=[
 ['Overview',LayoutDashboard],['Applications',AppWindow],['Projects',FolderKanban],['Gaming',Gamepad2],
 ['Focus',Timer],['Planner',ListTodo],['Calendar',CalendarDays],['Web history',Globe2],['Dashboards',PanelsTopLeft],['Settings',Settings2]
];
const empty:Overview={totals:{active:0,coding:0,gaming:0,productive:0,focused:0,idle:0},productivity:0,focus:0,days:{},apps:[],categories:[],projects:[],labels:[],nested:[],recent:[]};
function Mark(){return <svg viewBox="0 0 48 48" className="brand-mark" aria-hidden="true"><defs><linearGradient id="mark-gradient" x1="0" y1="0" x2="1" y2="1"><stop stopColor="#67c8ff"/><stop offset="1" stopColor="#a47aff"/></linearGradient></defs><path d="M24 3 29.5 16.5 44 24 29.5 29.5 24 45 18 30 4 24 18 17Z" fill="#23234a" stroke="url(#mark-gradient)" strokeWidth="3.2" strokeLinejoin="round"/><path d="m24 13 3 8 8 3-8 3-3 9-3-9-8-3 8-3Z" fill="#9f83ff" opacity=".65"/></svg>}
function DatePicker({preset,setPreset,custom,setCustom}:{preset:Preset;setPreset:(p:Preset)=>void;custom:[string,string];setCustom:(v:[string,string])=>void}){
 const [show,setShow]=useState(false),[draft,setDraft]=useState(custom),[err,setErr]=useState('');
 return <div className="popover-anchor"><button className="date-button" onClick={()=>setShow(!show)} aria-expanded={show}><CalendarRange size={17}/>{preset}<ChevronDown size={15}/></button>
 {show&&<><div className="popover-dismiss" onClick={()=>setShow(false)}/><div className="popover date-pop">
 <div className="popover-title">Date range</div>{presets.map(p=><button className={preset===p?'chosen':''} key={p} onClick={()=>{if(p==='Custom range'){setDraft(custom);setErr('');return}setPreset(p);setShow(false)}}>{p}</button>)}
 <div className="custom-range"><label>From<input type="date" value={draft[0]} onChange={e=>setDraft([e.target.value,draft[1]])}/></label><label>Through<input type="date" value={draft[1]} onChange={e=>setDraft([draft[0],e.target.value])}/></label>
 {err&&<small className="error">{err}</small>}<button className="primary" onClick={()=>{if(!draft[0]||!draft[1]||draft[1]<draft[0]||draft[0]<'1970-01-01'){setErr('Choose a valid range from 1970 onward.');return}setCustom(draft);setPreset('Custom range');setShow(false)}}>Apply range</button></div></div></>}
 </div>;
}
function App(){
 const [page,setPage]=useState('Overview'),[boot,setBoot]=useState<Bootstrap|null>(null),[data,setData]=useState<Overview>(empty),[previous,setPrevious]=useState<Overview|null>(null);
 const [preset,setPreset]=useState<Preset>('Last 7 days');
 const today=dateInput(new Date());const [custom,setCustom]=useState<[string,string]>([today,today]);
 const [clock,setClock]=useState(Date.now()),[version,setVersion]=useState(0),[failure,setFailure]=useState(''),[toast,setToast]=useState('');
 const [modal,setModal]=useState<{kind:string;row?:Row}|null>(null);
 const [search,setSearch]=useState(''),[searchOpen,setSearchOpen]=useState(false),[notices,setNotices]=useState(false);
 const range=useMemo(()=>rangeFor(preset,custom,new Date(clock)),[preset,custom,clock]);
 const close=useCallback(()=>setModal(null),[]);
 const open=useCallback((kind:string,row?:Row)=>setModal({kind,row}),[]);
 const notify=useCallback((s:string)=>setToast(s),[]);
 useEffect(()=>{if(!toast)return;const t=setTimeout(()=>setToast(''),4500);return()=>clearTimeout(t)},[toast]);
 const refresh=useCallback(async()=>{
  const b=await call<Bootstrap>('bootstrap');setBoot(b);setFailure('');return b;
 },[]);
 useEffect(()=>{
  refresh().catch(e=>setFailure(String(e)));
  const t=setInterval(()=>{setClock(Date.now());refresh().catch(()=>{})},15000);
  return()=>clearInterval(t);
 },[refresh]);
 useEffect(()=>{
  let live=true;
  async function load(){
   try{
    const d=await call<Overview>('overview',range);
    if(!live)return;setData(d);
    if(range.start>0&&preset!=='All time'){
     const prev=await call<Overview>('overview',{start:Math.max(0,range.start-(range.end-range.start)),end:range.start});
     if(live)setPrevious(prev);
    }else setPrevious(null);
   }catch(e){if(live)setFailure(String(e))}
  }
  if(boot)load();return()=>{live=false};
 },[range.start,range.end,preset,version,!!boot]);
 const run=useCallback(async(op:string,p:Row={})=>{
  try{const r=await call(op,p);await refresh();setVersion(v=>v+1);
   if(op==='import_legacy')notify('Imported '+r.imported+' records. '+r.skipped+' skipped.');
   else if(op==='import_aw')notify('Imported '+r.imported+' events. '+r.skipped+' skipped.');
   else if(op==='steam')notify('Read '+r.read+' Steam entries.');
   else if(op!=='notice_read')notify('Saved locally');
   return r;
  }catch(e){notify(String(e));throw e}
 },[refresh,notify]);
 const go=(p:string)=>{setPage(p);setSearchOpen(false);setNotices(false);window.scrollTo(0,0);document.querySelector('.main-scroll')?.scrollTo(0,0)};
 const matches=boot&&search.trim()?[...boot.apps.filter(a=>a.name.toLowerCase().includes(search.toLowerCase())).slice(0,4).map(a=>({name:a.name,page:'Applications'})),...boot.projects.filter(a=>a.name.toLowerCase().includes(search.toLowerCase())).slice(0,3).map(a=>({name:a.name,page:'Projects'})),...boot.tasks.filter(a=>a.title.toLowerCase().includes(search.toLowerCase())).slice(0,3).map(a=>({name:a.title,page:'Planner'}))]:[];
 const props=boot?{boot,data,range,open,run,go,search}:null;
 const pages:Record<string,React.ComponentType<any>>={Applications,WebHistory,Projects,Gaming,Focus,Planner,Calendar:CalendarPage,Dashboards:CustomDashboards,Settings};
 const Page=pages[page];
 const unread=boot?.notices.filter(n=>!n.read).length||0;
 return <div className="app-shell">
 <aside className="sidebar"><div className="brand"><Mark/><div><strong>NebulaTrack</strong><small>Track · Plan · Improve</small></div></div>
  <div className="side-label">WORKSPACE</div>
  <nav>{navigation.map(([name,Icon])=><button key={name} className={'nav-item '+(page===name?'selected':'')} onClick={()=>go(name)}><Icon size={19} strokeWidth={1.9}/><span>{name}</span>{page===name&&<i/>}</button>)}</nav>
  <div className="side-label quick-label">QUICK ACTIONS</div>
  <div className="quick-actions"><button onClick={()=>open('focus')}><Target size={16}/> Start focus</button><button onClick={()=>open('task')}><Plus size={16}/> Add task</button>
  <button onClick={()=>open('project')}><FolderKanban size={16}/> Add project</button><button onClick={()=>open('document')}><FileUp size={16}/> Import timetable</button></div>
  <div className="side-bottom"><span className={'status-dot '+(boot?.settings.tracking?'on':'')}/><div className="grow"><b>{boot?.settings.tracking?'Tracking enabled':'Tracking paused'}</b><small>{boot?.settings.tracking?boot.status:'Local storage'}</small></div>
   <button className="icon-button" title="Tracking settings" onClick={()=>open('tracking')}>{boot?.settings.tracking?<Pause size={16}/>:<Play size={16}/>}</button></div>
 </aside>
 <div className="main-scroll"><header className="topbar">
  <div className="search-wrap"><Search size={18}/><input placeholder="Search apps, projects, tasks…" value={search} onFocus={()=>setSearchOpen(true)} onChange={e=>{setSearch(e.target.value);setSearchOpen(true)}} onKeyDown={e=>{if(e.key==='Enter'){go(matches[0]?.page||'Applications')}if(e.key==='Escape')setSearchOpen(false)}}/><kbd>⌕</kbd>
  {searchOpen&&search&&<><div className="popover-dismiss" onClick={()=>setSearchOpen(false)}/><div className="popover search-pop">{matches.length?matches.map((m,i)=><button key={i} onClick={()=>go(m.page)}><span>{m.name}</span><small>{m.page}</small></button>):<button onClick={()=>go('Applications')}>Search activity records</button>}</div></>}</div>
  <div className="top-actions"><DatePicker preset={preset} setPreset={setPreset} custom={custom} setCustom={setCustom}/>
   <div className="popover-anchor"><button className="icon-button bell" aria-label="Notifications" onClick={()=>setNotices(!notices)}><Bell size={19}/>{unread>0&&<i/>}</button>
   {notices&&<><div className="popover-dismiss" onClick={()=>setNotices(false)}/><div className="popover notice-pop"><div className="popover-title">Notifications</div>
    {boot?.notices.length?boot.notices.slice(0,12).map(n=><div className="notice" key={n.id}><b>{n.message}</b><small>{stamp(n.created)}</small></div>):<p className="muted">No notifications yet.</p>}
    {!!unread&&<button onClick={()=>run('notice_read').catch(()=>{})}>Mark all read</button>}</div></>}</div>
  </div>
 </header>
 <main className={page==='Overview'?'content overview-content':'content'}>
  {failure&&<div className="error-banner">{failure} <button onClick={()=>refresh().catch(e=>setFailure(String(e)))}>Retry</button></div>}
  {!boot?<div className="loading"><Mark/><h1>NebulaTrack</h1><p>Connecting to the local database…</p>{failure&&<p>Open the Tauri desktop application to connect.</p>}</div>:
   page==='Overview'?<Dashboard boot={boot} data={data} previous={previous} range={range} go={go} open={open} rangeLabel={preset}/>:
   Page&&props?<Page {...props}/>:null}
 </main>
 </div>
 {modal&&boot&&<Dialog key={modal.kind+(modal.row?.id||'')} kind={modal.kind} row={modal.row} boot={boot} close={close} run={run}/>}
 {toast&&<div className="toast" role="status"><span>{toast}</span><button className="icon-button" onClick={()=>setToast('')} aria-label="Dismiss"><X size={16}/></button></div>}
 </div>;
}
createRoot(document.getElementById('root')!).render(<React.StrictMode><App/></React.StrictMode>);
