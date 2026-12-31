import { useEffect,useState } from 'react';
import { Plus,RefreshCw,Pause,Play,ShieldCheck,FileUp,Timer,CalendarDays,FolderKanban,Download,Upload,SlidersHorizontal,Trash2,Globe2 } from 'lucide-react';
import type { Bootstrap,Overview,Range,Row,Widget,Dashboard as DashConfig } from './types';
import { call } from './api';
import { duration,stamp,rangeFor } from './range';
import { ActivityChart,Donut } from './charts';
import { Panel,Empty,BarList,Legend } from './ui';
type Props={boot:Bootstrap;data:Overview;range:Range;open:(kind:string,row?:any)=>void;run:(op:string,p?:Row)=>Promise<any>;go:(p:string)=>void;search:string};
function Action({children,onClick}:{children:React.ReactNode;onClick:()=>void}){return <button className="primary" onClick={onClick}>{children}</button>}
export function Applications({boot,data,range,open,search}:Props){
 const [appSort,setAppSort]=useState('usage');
 const [q,setQ]=useState(search),[sort,setSort]=useState('newest'),[cat,setCat]=useState(''),[offset,setOffset]=useState(0),[rows,setRows]=useState<Row[]>([]),[tab,setTab]=useState<'sessions'|'apps'>('sessions'),[error,setError]=useState('');
 useEffect(()=>{setQ(search)},[search]);
 useEffect(()=>{
  let live=true;if(tab==='apps')return;
  call<Row[]>('sessions',{...range,search:q,sort,category:cat?+cat:undefined,offset}).then(r=>{if(live){setRows(r);setError('')}}).catch(e=>{if(live)setError(String(e))});
  return()=>{live=false};
 },[range.start,range.end,q,sort,cat,offset,tab,boot.apps]);
 const visible=new Set(data.apps.map(a=>a.id));
 const apps=boot.apps.filter(a=>visible.has(a.id)&&(a.name+' '+a.executable).toLowerCase().includes(q.toLowerCase())&&(!cat||a.category_id===+cat)).sort((a,b)=>appSort==='name'?a.name.localeCompare(b.name):(data.apps.find(x=>x.id===b.id)?.seconds||0)-(data.apps.find(x=>x.id===a.id)?.seconds||0));
 return <><div className="page-heading"><div><div className="eyebrow">ACTIVITY LIBRARY</div><h1>Applications</h1><p>Inspect sessions and manage application classifications.</p></div><button onClick={()=>open('category')}><Plus size={16}/> Category</button></div>
 <Panel title="Activity records" action={<div className="seg"><button className={tab==='sessions'?'active':''} onClick={()=>setTab('sessions')}>Sessions</button><button className={tab==='apps'?'active':''} onClick={()=>setTab('apps')}>Applications</button></div>}>
  <div className="toolbar"><input placeholder="Search applications or window titles" value={q} onChange={e=>{setQ(e.target.value);setOffset(0)}}/><select value={cat} onChange={e=>{setCat(e.target.value);setOffset(0)}}><option value="">All categories</option>{boot.categories.map(c=><option key={c.id} value={c.id}>{c.name}</option>)}</select>
  {tab==='apps'&&<select value={appSort} onChange={e=>setAppSort(e.target.value)}><option value="usage">Most used</option><option value="name">Name</option></select>}
  {tab==='sessions'&&<select value={sort} onChange={e=>{setSort(e.target.value);setOffset(0)}}><option value="newest">Newest first</option><option value="oldest">Oldest first</option><option value="longest">Longest</option><option value="name">App name</option></select>}</div>
  {error&&<p className="error">{error}</p>}
  <div className="table-wrap"><table><thead><tr>{(tab==='sessions'?['Application','Window / source','Started','Active','Category','']:['Application','Executable','Category','Tracking','']).map((v,i)=><th key={i}>{v}</th>)}</tr></thead>
  <tbody>{tab==='sessions'?rows.map(r=><tr key={r.id}><td><b>{r.name}</b></td><td className="muted">{r.title||r.source}</td><td>{stamp(r.start)}</td><td>{duration(r.active)}</td><td><span className="pill">{r.category}</span></td><td><button onClick={()=>open('session',r)}>Edit</button></td></tr>):
    apps.map(r=><tr key={r.id}><td><b>{r.name}</b></td><td>{r.executable||'—'}</td><td>{r.category}</td><td>{r.excluded?'Excluded':'Included'}</td><td><button onClick={()=>open('app',r)}>Edit</button></td></tr>)}</tbody></table></div>
  {(tab==='sessions'?!rows.length:!apps.length)&&<Empty text="No matching records."/>}
  {tab==='sessions'&&<div className="toolbar"><button disabled={!offset} onClick={()=>setOffset(Math.max(0,offset-200))}>Previous</button><button disabled={rows.length<200} onClick={()=>setOffset(offset+200)}>Next</button></div>}
 </Panel></>;
}
export function Projects({boot,data,range,open}:Props){
 const [selected,setSelected]=useState<number>(0),[detail,setDetail]=useState<Overview|null>(null),[bucket,setBucket]=useState<'day'|'week'|'month'|'year'>('day');
 const id=selected||boot.projects[0]?.id;
 useEffect(()=>{let live=true;if(!id){setDetail(null);return}call<Overview>('overview',{...range,project:id}).then(v=>{if(live)setDetail(v)}).catch(()=>{});return()=>{live=false}},[id,range.start,range.end,data.totals.active]);
 return <><div className="page-heading"><div><div className="eyebrow">WORKSPACE</div><h1>Projects</h1><p>Compare projects and classify individual sessions.</p></div><Action onClick={()=>open('project')}><Plus size={16}/> New project</Action></div>
 <div className="two-col"><Panel title="Project library"><div className="stack-list">{boot.projects.map(p=><button key={p.id} className={'list-card '+(id===p.id?'selected':'')} onClick={()=>setSelected(p.id)}><FolderKanban size={18} style={{color:p.color}}/><span className="grow"><b>{p.name}</b><small>{p.description||'Project'}</small></span></button>)}</div>{!boot.projects.length&&<Empty text="Create your first project."/>}</Panel>
 <Panel title="Project distribution">{data.projects.length?<><Donut data={data.projects}/><Legend data={data.projects}/></>:<Empty/>}</Panel></div>
 {id&&detail&&<Panel title={boot.projects.find(p=>p.id===id)?.name||'Project'} subtitle="Project activity in the selected range" action={<div className="toolbar"><select value={bucket} onChange={e=>setBucket(e.target.value as typeof bucket)}>{['day','week','month','year'].map(v=><option key={v} value={v}>{v}</option>)}</select><button onClick={()=>open('assign',boot.projects.find(p=>p.id===id))}>Assign apps</button><button onClick={()=>open('project',boot.projects.find(p=>p.id===id))}>Edit</button></div>}>
 <div className="big-number">{duration(detail.totals.active)}</div><ActivityChart data={detail.days} range={range} mode="area" bucket={bucket}/>{detail.apps.length>0&&<BarList data={detail.apps}/>}</Panel>}</>;
}
export function Gaming({boot,data,range,run}:Props){
 const [busy,setBusy]=useState(false);const gamingCat=boot.categories.find(c=>c.name==='Gaming')?.id;
 const [games,setGames]=useState<Overview|null>(null);
 useEffect(()=>{let live=true;if(!gamingCat)return;call<Overview>('overview',{...range,category:gamingCat}).then(v=>{if(live)setGames(v)}).catch(()=>{});return()=>{live=false}},[gamingCat,range.start,range.end,data.totals.active]);
 return <><div className="page-heading"><div><div className="eyebrow">PLAY ANALYTICS</div><h1>Gaming</h1><p>Tracked gaming sessions and local Steam statistics.</p></div><Action onClick={()=>{setBusy(true);run('steam').catch(()=>{}).finally(()=>setBusy(false))}}><RefreshCw size={16}/> {busy?'Reading…':'Refresh Steam'}</Action></div>
 <div className="two-col"><Panel title="Tracked playtime" subtitle="Selected date range"><div className="big-number">{duration(games?.totals.active||0)}</div>{games&&<ActivityChart data={games.days} range={range} mode="bar"/>}</Panel>
 <Panel title="Games played">{games?.apps.length?<BarList data={games.apps}/>:<Empty text="Assign the Gaming category to non-Steam games in Applications."/>}</Panel></div>
 <Panel title="Steam library snapshot" subtitle="Lifetime and recent values reported by local Steam files. These are independent of the date filter.">
 {boot.steam.length?<div className="table-wrap"><table><thead><tr><th>Game</th><th>Lifetime</th><th>Last 2 weeks</th><th>Last played</th></tr></thead><tbody>{boot.steam.map(s=><tr key={s.steam_id}><td>{s.title}</td><td>{duration(s.minutes*60)}</td><td>{duration(s.recent_minutes*60)}</td><td>{s.last_played?stamp(s.last_played):'—'}</td></tr>)}</tbody></table></div>:<Empty text="Refresh to read the local Steam installation."/>}</Panel></>;
}
export function Planner({boot,open,run,go}:Props){
 const upcoming=boot.events.filter(e=>e.end>Date.now()/1000).slice(0,6);
 return <><div className="page-heading"><div><div className="eyebrow">TIME MANAGEMENT</div><h1>Planner</h1><p>Organize tasks, schedules and reminders locally.</p></div><div className="toolbar"><button onClick={()=>open('plan')}>Plan tasks</button><Action onClick={()=>open('task')}><Plus size={16}/> Add task</Action></div></div>
 <div className="two-col"><Panel title="Task list" subtitle="Priorities and due dates">
 {boot.tasks.length?<div className="stack-list">{boot.tasks.map(t=><div className="list-card" key={t.id}><input type="checkbox" checked={!!t.done} onChange={e=>run('task_save',{...t,done:e.target.checked}).catch(()=>{})}/><button className={'plain grow '+(t.done?'done':'')} onClick={()=>open('task',t)}><b>{t.title}</b><small>{t.priority} · {t.due?stamp(t.due):'No deadline'}</small></button></div>)}</div>:<Empty text="Add a task to get started."/>}</Panel>
 <Panel title="Upcoming schedule" action={<button onClick={()=>go('Calendar')}>Calendar</button>}>
 {upcoming.length?<div className="stack-list">{upcoming.map(e=><button className="list-card" key={e.id} onClick={()=>open('event',e)}><CalendarDays size={18}/><span><b>{e.title}</b><small>{stamp(e.start)}</small></span></button>)}</div>:<Empty text="No upcoming calendar blocks."/>}</Panel></div>
 <div className="drop-card" onClick={()=>open('document')} role="button" tabIndex={0} onKeyDown={e=>{if(e.key==='Enter')open('document')}}><FileUp size={26}/><div><b>Import a timetable</b><p>Drop a PDF or Word document into the importer and review suggested blocks.</p></div><button>Open importer</button></div></>;
}
export function CalendarPage({boot,range,open,run}:Props){
 const [message,setMessage]=useState('');
 const events=boot.events.filter(e=>e.end>range.start&&e.start<range.end);
 async function importFile(file?:File){if(!file)return;try{const r=await run('import_ics',{text:await file.text()});setMessage(r.note+' Imported '+r.imported)}catch(e){setMessage(String(e))}}
 async function exportFile(){try{const r=await call<{text:string}>('export_ics');const url=URL.createObjectURL(new Blob([r.text],{type:'text/calendar'}));const a=document.createElement('a');a.href=url;a.download='nebulatrack.ics';a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)}catch(e){setMessage(String(e))}}
 return <><div className="page-heading"><div><div className="eyebrow">SCHEDULE</div><h1>Calendar</h1><p>Events in the selected date range.</p></div><Action onClick={()=>open('event')}><Plus size={16}/> Add event</Action></div>
 <Panel title="Calendar events" action={<div className="toolbar"><label className="button"><Upload size={15}/> Import ICS<input hidden type="file" accept=".ics,text/calendar" onChange={e=>importFile(e.target.files?.[0])}/></label><button onClick={exportFile}><Download size={15}/> Export</button></div>}>
 {message&&<p className="muted">{message}</p>}
 {events.length?<div className="stack-list">{events.map(e=><button className="list-card" key={e.id} onClick={()=>open('event',e)}><CalendarDays size={18}/><span><b>{e.title}</b><small>{stamp(e.start)} – {stamp(e.end)}</small></span></button>)}</div>:<Empty text="No events in this range. Choose a custom range to view future events."/>}</Panel>
 <Panel title="Connected calendars" subtitle="Read-only HTTPS iCalendar feeds" action={<button onClick={()=>open('feed')}><Plus size={15}/> Connect</button>}>
 {boot.feeds.length?boot.feeds.map(f=><div className="setting-row" key={f.id}><span><b>{f.name}</b><small>Updated {f.updated?stamp(f.updated):'never'}</small></span><div className="toolbar"><button onClick={()=>run('feed_sync',{id:f.id}).then(r=>setMessage(r.note)).catch(e=>setMessage(String(e)))}>Refresh</button><button className="danger" onClick={()=>{if(window.confirm('Disconnect calendar? Existing imported events will remain.'))run('feed_delete',{id:f.id}).catch(()=>{})}}>Disconnect</button></div></div>):<Empty text="No connected feeds."/>}
 <p className="muted">Recurring events are expanded from one year ago to two years ahead. Unsupported rules are skipped.</p></Panel></>;
}
export function Focus({boot,open,run}:Props){
 const [now,setNow]=useState(Date.now());
 useEffect(()=>{const t=setInterval(()=>setNow(Date.now()),1000);return()=>clearInterval(t)},[]);
 const r=boot.run[0],left=Math.max(0,Math.ceil((r?.planned_end||0)-now/1000));
 return <><div className="page-heading"><div><div className="eyebrow">DEEP WORK</div><h1>Focus</h1><p>Time a deliberate work session and keep its history.</p></div></div>
 <Panel title={r?.title||'Focus timer'}><div className="timer-face"><Timer size={25}/><strong>{String(Math.floor((r?left:1500)/60)).padStart(2,'0')}:{String((r?left:1500)%60).padStart(2,'0')}</strong>
 {r?<button className="primary" onClick={()=>run('focus_stop').catch(()=>{})}><Pause size={16}/> End session</button>:<button className="primary" onClick={()=>open('focus')}><Play size={16}/> Start focus</button>}</div></Panel>
 <Panel title="Session history">{boot.focus.length?<div className="timeline">{boot.focus.map(f=><div key={f.id}><b>{f.title}</b><span className="grow">{stamp(f.start)}</span>{duration(f.seconds)}</div>)}</div>:<Empty text="Completed focus sessions appear here."/>}</Panel></>;
}
export function CustomDashboards({boot,range,open,run}:Props){
 const [selected,setSelected]=useState(0);const d=boot.dashboards.find(x=>x.id===selected)||boot.dashboards[0];
 let config:DashConfig={widgets:[]};try{if(d)config=JSON.parse(d.config)}catch{}
 return <><div className="page-heading"><div><div className="eyebrow">ANALYTICS STUDIO</div><h1>Custom dashboards</h1><p>Save reusable views with independent filters.</p></div><Action onClick={()=>open('dashboard')}><Plus size={16}/> New dashboard</Action></div>
 {d?<><div className="toolbar"><select value={d.id} onChange={e=>setSelected(+e.target.value)}>{boot.dashboards.map(x=><option key={x.id} value={x.id}>{x.name}</option>)}</select><button onClick={()=>open('dashboard',d)}><SlidersHorizontal size={15}/> Edit widgets</button><button onClick={()=>open('delete',{table:'dashboards',id:d.id,name:d.name})}><Trash2 size={15}/> Delete</button></div>
 <div className="widget-grid">{config.widgets.map(w=><WidgetView key={w.id} widget={w} range={range}/>)}</div></>:<Empty text="Create a dashboard to arrange your own charts and tables."/>}
 </>;
}
function WidgetView({widget:w,range}:{widget:Widget;range:Range}){
 const [data,setData]=useState<Overview|null>(null);
 const r=w.preset?rangeFor(w.preset,w.custom):range;
 useEffect(()=>{let live=true;call<Overview>('overview',{...r,app:w.app,project:w.project,category:w.category,apps:w.apps,projects:w.projects,categories:w.categories}).then(v=>{if(live)setData(v)}).catch(()=>{});return()=>{live=false}},[r.start,r.end,w.app,w.project,w.category,w.apps,w.projects,w.categories]);
 return <Panel title={w.title} subtitle={w.preset||'Global date range'}>{!data?<Empty text="Loading…"/>:w.type==='donut'||w.type==='nested'?<><Donut data={data.categories} nested={w.type==='nested'} detail={data.nested}/><Legend data={data.categories}/></>:w.type==='table'?<div className="table-wrap"><table><thead><tr><th>Application</th><th>Active time</th></tr></thead><tbody>{data.apps.map(a=><tr key={a.id}><td>{a.name}</td><td>{duration(a.seconds)}</td></tr>)}</tbody></table></div>:<ActivityChart data={data.days} range={r} mode={w.type}/>}</Panel>;
}
export function WebHistory({boot,range,run,open}:Props){
 const [search,setSearch]=useState(''),[data,setData]=useState<Row|null>(null),[message,setMessage]=useState(''),[tick,setTick]=useState(0);
 useEffect(()=>{const timer=setInterval(()=>setTick(v=>v+1),15000);return()=>clearInterval(timer)},[]);
 useEffect(()=>{let live=true;call<Row>('web_overview',{...range,search}).then(v=>{if(live)setData(v)}).catch(e=>setMessage(String(e)));return()=>{live=false}},[range.start,range.end,search,boot.web_tracking,tick]);
 async function importHistory(){try{const r=await run('web_import',{since:0});setMessage('Imported '+r.imported+' pages. '+r.skipped+' skipped.')}catch(e){setMessage(String(e))}}
 const total=data?.totals||{};
 return <><div className="page-heading"><div><div className="eyebrow">BROWSER ACTIVITY</div><h1>Web history</h1><p>Local visits from the optional browser sensor or ActivityWatch. Browser time is separate from desktop totals.</p></div>
  <div className="toolbar"><button onClick={importHistory}><Upload size={15}/> Import recent history</button><button onClick={()=>open('tracking')}>Privacy settings</button></div></div>
 <div className="setup-banner"><Globe2 size={16}/><span>{boot.web_tracking?'Web history collection is on from its opt-in date.':'Page URLs are off. Enable them explicitly in tracking settings.'}</span></div>
 {message&&<p className="muted">{message}</p>}
 <div className="web-stats"><div><span>Distinct pages</span><b>{total.pages||0}</b></div><div><span>Domains</span><b>{total.domains||0}</b></div><div><span>Visits</span><b>{total.visits||0}</b></div><div><span>Observed browser time</span><b>{duration(total.seconds||0)}</b></div></div>
 <div className="two-col"><Panel title="Top domains">{data?.domains?.length?<BarList data={data.domains.map((d:any,i:number)=>({id:i,name:d.domain,seconds:d.seconds}))}/>:<Empty text="No domains in this range."/>}</Panel>
 <Panel title="Page visits" subtitle="Query strings and fragments are removed before local storage.">
 <div className="toolbar"><input placeholder="Search page title or URL" value={search} onChange={e=>setSearch(e.target.value)}/></div>
 {data?.pages.length?<div className="table-wrap"><table><thead><tr><th>Page</th><th>Domain</th><th>Visits</th><th>Observed</th><th>Last visit</th><th/></tr></thead><tbody>{data.pages.map((p:Row,i:number)=><tr key={p.url+i}><td><b>{p.title||p.url}</b><small className="muted block">{p.url}</small></td><td>{p.domain}</td><td>{p.visits}</td><td>{duration(p.seconds)}</td><td>{stamp(p.last_visit)}</td><td><span title="Saved locally">Local</span></td></tr>)}</tbody></table></div>:<Empty text="No browser page events in this date range. Start the ActivityWatch web watcher, then enable local collection or import its latest events."/>}
 </Panel></div></>;
}
export function Settings({boot,open,run}:Props){
 return <><div className="page-heading"><div><div className="eyebrow">PREFERENCES</div><h1>Settings</h1><p>Control collection, integrations and local data.</p></div></div>
 <Panel title="Tracking & privacy" subtitle={boot.status}><div className="setting-row"><span><b>Activity collection</b><small>Only runs while NebulaTrack is open.</small></span><button onClick={()=>run('settings',{tracking:!boot.settings.tracking}).catch(()=>{})}>{boot.settings.tracking?<><Pause size={15}/> Pause</>:<><Play size={15}/> Start</>}</button></div>
 <div className="setting-row"><span><b>Launch when I sign in</b><small>Open NebulaTrack automatically after you log in to Linux.</small></span><button aria-pressed={boot.settings.autostart} onClick={()=>run('settings',{autostart:!boot.settings.autostart}).catch(()=>{})}>{boot.settings.autostart?'On':'Off'}</button></div>
 <div className="setting-row"><span><b>Sensor and break settings</b><small>Choose source, title collection and break interval.</small></span><button onClick={()=>open('tracking')}>Configure</button></div>
 <div className="setting-row"><span><b>Application exclusions</b><small>Exclude apps in Applications → Edit.</small></span></div>
 <div className="setting-row"><span><b>Delete history</b><small>Remove sessions fully contained in the chosen range.</small></span><button className="danger" onClick={()=>open('deleteHistory')}>Delete history</button></div></Panel>
 <Panel title="Integrations"><div className="setting-row"><span><b>Dayframe / PC Ledger</b><small>Import a closed, checkpointed SQLite snapshot. Original files remain unchanged.</small></span>
 <label className="button"><Upload size={15}/> Import database<input hidden type="file" accept=".sqlite,.sqlite3,.db" onChange={async e=>{const f=e.target.files?.[0];if(!f)return;try{if(f.size>20*1024*1024)throw new Error('Database exceeds 20 MB');await run('import_legacy',{bytes:Array.from(new Uint8Array(await f.arrayBuffer()))})}catch{}}}/></label></div>
 <div className="setting-row"><span><b>Browser extension</b><small>Install the optional local extension for Chromium or Firefox to collect active page time. It starts off and skips private windows.</small></span><a className="button" href="https://github.com/SanjoDev69/NebulaTrack/tree/main/browser-extension" target="_blank" rel="noreferrer">Setup guide</a></div>
 <div className="setting-row"><span><b>ActivityWatch</b><small>Import the latest 1,000 window events per bucket.</small></span><button onClick={()=>run('import_aw').catch(()=>{})}><Upload size={15}/> Import</button></div>
 <div className="setting-row"><span><b>Local and hosted AI</b><small>Optional suggestions with explicit consent for hosted providers.</small></span><button onClick={()=>open('ai')}>Open assistant</button></div>
 <div className="setting-row"><span><b>Sensor guide</b><small>GNOME extension, X11 and ActivityWatch setup.</small></span><ShieldCheck size={20}/></div></Panel></>;
}
