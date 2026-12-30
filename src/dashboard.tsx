import { useEffect, useState } from 'react';
import { Clock3, Code2, Gamepad2, CircleCheck, Target, Sparkles, Layers3, Activity, FolderKanban, Radio, ListTodo } from 'lucide-react';
import type { Bootstrap, Overview, Range } from './types';
import { call } from './api';
import { compare,duration,stamp } from './range';
import { ActivityChart, Donut, Spark } from './charts';
import { Panel, IconBox, Empty, Legend, BarList, LinkButton } from './ui';
export type DashboardProps={boot:Bootstrap;data:Overview;previous:Overview|null;range:Range;go:(page:string)=>void;open:(kind:string,row?:any)=>void;rangeLabel:string};
export function Dashboard({boot,data,previous,range,go,open,rangeLabel}:DashboardProps){
 const [mode,setMode]=useState<'stacked'|'line'|'area'>('stacked');
 const [donut,setDonut]=useState(false);
 const [bucket,setBucket]=useState<'day'|'week'|'month'>('day');
 const [project,setProject]=useState<number|undefined>();
 const [projectData,setProjectData]=useState<Overview|null>(null);
 const projectId=project||data.projects.find(p=>p.id>0)?.id;
 useEffect(()=>{
  let live=true;
  if(!projectId){setProjectData(null);return}
  call<Overview>('overview',{...range,project:projectId}).then(v=>{if(live)setProjectData(v)}).catch(()=>{if(live)setProjectData(null)});
  return()=>{live=false};
 },[projectId,range.start,range.end,data.totals.active]);
 const days=Object.values(data.days);
 const cards=[
  {title:'Total usage',value:duration(data.totals.active),icon:Clock3,color:'violet',hex:'#8074ff',series:days.map(d=>d.active),change:compare(data.totals.active,previous?.totals.active||0)},
  {title:'Coding time',value:duration(data.totals.coding),icon:Code2,color:'cyan',hex:'#35cbdc',series:days.map(d=>d.coding),change:compare(data.totals.coding,previous?.totals.coding||0)},
  {title:'Gaming time',value:duration(data.totals.gaming),icon:Gamepad2,color:'pink',hex:'#ec61b3',series:days.map(d=>d.gaming),change:compare(data.totals.gaming,previous?.totals.gaming||0)},
  {title:'Productivity',value:data.totals.active?Math.round(data.productivity)+'%':'—',icon:CircleCheck,color:'teal',hex:'#25cbb1',series:days.map(d=>d.active?100*d.productive/d.active:0),change:previous?.totals.active?((data.productivity-previous.productivity>=0?'+':'')+(data.productivity-previous.productivity).toFixed(1)+' pp vs prior'):'No prior data'},
  {title:'Focus score',value:data.totals.active?data.focus.toFixed(1)+'/10':'—',icon:Target,color:'magenta',hex:'#ed5c9e',series:[],change:previous?.totals.active?((data.focus-previous.focus>=0?'+':'')+(data.focus-previous.focus).toFixed(1)+' vs prior'):'No prior data'}];
 const hour=new Date().getHours();const greeting=hour<12?'Good morning':hour<18?'Good afternoon':'Good evening';
 const games=data.apps.filter(a=>a.category==='Gaming');
 return <>
  <div className="hero"><div className="hero-copy"><span className="hero-sun"><Sparkles size={25}/></span><div><div className="eyebrow">SYSTEM OVERVIEW</div><h1>{greeting}!</h1><p>Your activity at a glance · {rangeLabel}</p></div></div><span className="hero-quote">“Small steps. Big progress.” <Sparkles size={14}/></span></div>
  <div className="kpi-grid">{cards.map(c=><article className={'kpi '+c.color} key={c.title}>
   <div className="kpi-content"><IconBox icon={c.icon} color={c.color}/><div><div className="kpi-label">{c.title}</div><div className="kpi-value">{c.value}</div><div className="kpi-change">{c.change}</div></div></div>
   {c.series.length>0?<Spark values={c.series} color={c.hex}/>:<div className="kpi-note">25m continuity</div>}
  </article>)}</div>
  {(!boot.settings.tracking||boot.status.startsWith('No active')||boot.status.startsWith('Waiting'))&&<div className="setup-banner"><Radio size={17}/><span>{boot.settings.tracking?'No active sensor is reporting. Check your tracking setup.':'Tracking is paused. Start a sensor to collect real activity.'}</span><button onClick={()=>open('tracking')}>Set up tracking</button></div>}
  <div className="dashboard-grid">
   <Panel title="Usage breakdown" action={<button className="small-select" onClick={()=>setDonut(!donut)}>{donut?'Nested':'Categories'} ▾</button>}>
    {data.categories.length?<><Donut data={data.categories} nested={donut} detail={data.nested}/><Legend data={data.categories}/></>:<div className="empty-donut"><div className="donut-placeholder"><b>0m</b><span>Tracked</span></div><span>Categories appear after tracking starts</span></div>}
   </Panel>
   <Panel title="Activity timeline" subtitle={'Active time by '+bucket} action={<div className="compact-controls"><select className="small-select" value={bucket} onChange={e=>setBucket(e.target.value as typeof bucket)}><option value="day">Day</option><option value="week">Week</option><option value="month">Month</option></select><select className="small-select" value={mode} onChange={e=>setMode(e.target.value as typeof mode)}><option value="stacked">Stacked</option><option value="line">Line</option><option value="area">Area</option></select></div>}>
    <ActivityChart data={data.days} range={range} mode={mode} bucket={bucket}/><div className="chart-key"><span><i style={{background:'#7181ff'}}/>Coding</span><span><i style={{background:'#a65cff'}}/>Gaming</span><span><i style={{background:'#495579'}}/>Other</span></div>
   </Panel>
   <Panel title="Top applications" action={<LinkButton onClick={()=>go('Applications')}>See all</LinkButton>}>
    {data.apps.length?<BarList data={data.apps} onClick={()=>go('Applications')}/>:<Empty text="No applications tracked yet."/>}
   </Panel>
  </div>
  <div className="lower-grid">
   <Panel title="Project insights" subtitle="Time by assigned project" action={<select className="small-select" value={projectId||''} onChange={e=>setProject(+e.target.value)}><option value="">Select project</option>{boot.projects.map(p=><option key={p.id} value={p.id}>{p.name}</option>)}</select>}>
    {projectData&&projectId?<><div className="insight-summary"><IconBox icon={FolderKanban}/><div><b>{boot.projects.find(p=>p.id===projectId)?.name}</b><p>{duration(projectData.totals.active)} tracked</p></div></div><ActivityChart data={projectData.days} range={range} mode="area" height={140}/></>:<Empty text="Create a project and assign applications." action={<button className="subtle" onClick={()=>open('project')}>Add project</button>}/>}
   </Panel>
   <Panel title="Gaming stats" action={<LinkButton onClick={()=>go('Gaming')}>See all</LinkButton>}>
    {games.length?<BarList data={games}/>:<Empty text="No gaming sessions in this range."/>}
    <div className="panel-foot"><Gamepad2 size={15}/> {boot.steam.length?'Steam snapshot available':'Steam integration available in Gaming'}</div>
   </Panel>
  </div>
  <Panel title="Recent activity" action={<LinkButton onClick={()=>go('Applications')}>View sessions</LinkButton>}>
   {data.recent.length?<div className="timeline">{data.recent.slice(0,5).map(r=><button key={r.id} onClick={()=>open('session',r)}><span className="timeline-dot"/><b>{r.name}</b><span className="grow">{r.title||r.category}</span><span>{duration(r.active,true)}</span><time>{stamp(r.start)}</time></button>)}</div>:<Empty text="Your recent sessions will appear here."/>}
  </Panel>
 </>;
}
