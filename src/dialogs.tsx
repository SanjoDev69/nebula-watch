import { useEffect,useState,useRef,type FormEvent,type ReactNode } from 'react';
import { X,Trash2,Upload,ArrowUp,ArrowDown,Plus,FileText,ShieldCheck } from 'lucide-react';
import { call } from './api';
import { datetimeInput,epoch,dateInput,stamp,presets } from './range';
import { monday,repeatBlocks,suggestTasks,editBlock,type Block } from './planning';
import type { Bootstrap,Row,Widget,Dashboard,Preset } from './types';

type Props={kind:string;row?:Row;boot:Bootstrap;close:()=>void;run:(op:string,p?:Row)=>Promise<any>};
function Field({label,children}:{label:string;children:ReactNode}){return <label className="field"><span>{label}</span>{children}</label>}
function Choice({name,rows,value,empty='None'}:{name:string;rows:Row[];value?:number|string|null;empty?:string}){
 return <select name={name} defaultValue={value??''}><option value="">{empty}</option>{rows.map(r=><option key={r.id} value={r.id}>{r.name}</option>)}</select>;
}
function value(f:FormData,k:string){return String(f.get(k)??'')}
function number(f:FormData,k:string){return value(f,k)?Number(value(f,k)):undefined}
export function Dialog(props:Props){
 const {kind,row:r={},boot,close,run}=props;
 const [error,setError]=useState(''),[busy,setBusy]=useState(false);
 const ref=useRef<HTMLDivElement>(null);
 useEffect(()=>{
  const prev=document.activeElement as HTMLElement|null;
  ref.current?.focus();
  const key=(e:KeyboardEvent)=>{if(e.key==='Escape'&&!busy)close();if(e.key==='Tab'){
   const els=Array.from(ref.current?.querySelectorAll<HTMLElement>('button:not(:disabled),input:not(:disabled),select,textarea,[tabindex="0"]')||[]);
   if(!els.length)return;if(e.shiftKey&&document.activeElement===els[0]){e.preventDefault();els[els.length-1].focus()}else if(!e.shiftKey&&document.activeElement===els[els.length-1]){e.preventDefault();els[0].focus()}
  }};
  document.addEventListener('keydown',key);return()=>{document.removeEventListener('keydown',key);prev?.focus()};
 },[busy,close]);
 async function perform(fn:()=>Promise<void>){setBusy(true);setError('');try{await fn();close()}catch(e){setError(String(e))}finally{setBusy(false)}}
 const titles:Record<string,string>={task:'Task',event:'Calendar event',project:'Project',category:'New category',app:'Application settings',session:'Edit activity session',tracking:'Tracking settings',focus:'Start focus session',assign:'Assign applications',delete:'Confirm deletion',deleteHistory:'Delete activity history',document:'Import timetable',plan:'Plan tasks',dashboard:'Dashboard editor',ai:'AI assistant',feed:'Connect calendar'};
 async function submit(e:FormEvent<HTMLFormElement>){
  e.preventDefault();const f=new FormData(e.currentTarget);
  await perform(async()=>{
   const common={id:r.id};
   switch(kind){
    case 'task':await run('task_save',{...common,title:value(f,'title'),notes:value(f,'notes'),priority:value(f,'priority'),due:value(f,'due')?epoch(value(f,'due')):null,done:f.has('done'),project_id:number(f,'project')});break;
    case 'event':{const start=epoch(value(f,'start')),end=epoch(value(f,'end'));await run('event_save',{...common,title:value(f,'title'),start,end,notes:value(f,'notes'),reminder:f.has('reminder')?start-600:null});break}
    case 'project':await run('project_save',{...common,name:value(f,'name'),description:value(f,'description'),color:value(f,'color')});break;
    case 'category':await run('category_add',{name:value(f,'name'),color:value(f,'color')});break;
    case 'app':await run('app_update',{...common,category_id:number(f,'category'),excluded:f.has('excluded'),apply_history:f.has('history')});break;
    case 'tracking':await run('settings',{tracking:f.has('tracking'),title_tracking:f.has('titles'),web_tracking:f.has('web_tracking'),source:value(f,'source'),break_minutes:number(f,'break')});break;
    case 'focus':await run('focus_start',{title:value(f,'title'),minutes:number(f,'minutes')});break;
    case 'delete':await run('delete',{table:r.table,id:r.id});break;
    case 'deleteHistory':await run('delete_history',{start:epoch(value(f,'start')),end:epoch(value(f,'end'))});break;
    case 'feed':await run('feed_add',{name:value(f,'name'),url:value(f,'url')});break;
   }
  });
 }
 const special=['document','plan','dashboard','session','assign','ai'].includes(kind);
 return <div className="modal-backdrop" onMouseDown={e=>{if(e.target===e.currentTarget&&!busy)close()}}>
  <div className={'modal '+(['document','plan','dashboard','session','assign','ai'].includes(kind)?'wide':'')} role="dialog" aria-modal="true" aria-label={titles[kind]||kind} tabIndex={-1} ref={ref}>
   <div className="modal-head"><div><div className="eyebrow">NEBULATRACK</div><h2>{titles[kind]||kind}</h2></div><button className="icon-button" onClick={close} aria-label="Close"><X size={19}/></button></div>
   {special?<Special kind={kind} row={r} boot={boot} run={run} close={close}/>:<form onSubmit={submit} className="form-stack">
    {(kind==='task'||kind==='event'||kind==='focus')&&<Field label="Title"><input name="title" required defaultValue={r.title|| (kind==='focus'?'Focus session':'')}/></Field>}
    {kind==='task'&&<>
     <Field label="Notes"><textarea name="notes" defaultValue={r.notes||''}/></Field>
     <div className="form-grid"><Field label="Priority"><select name="priority" defaultValue={r.priority||'Normal'}>{['Low','Normal','High'].map(x=><option key={x}>{x}</option>)}</select></Field>
     <Field label="Due / reminder"><input type="datetime-local" name="due" defaultValue={r.due?datetimeInput(r.due):''}/></Field></div>
     <Field label="Project"><Choice name="project" rows={boot.projects} value={r.project_id}/></Field><label className="check"><input type="checkbox" name="done" defaultChecked={!!r.done}/> Completed</label></>}
    {kind==='event'&&<>
     <div className="form-grid"><Field label="Start"><input required type="datetime-local" name="start" defaultValue={datetimeInput(r.start||Date.now()/1000)}/></Field>
     <Field label="End"><input required type="datetime-local" name="end" defaultValue={datetimeInput(r.end||(Date.now()/1000+3600))}/></Field></div>
     <Field label="Notes"><textarea name="notes" defaultValue={r.notes||''}/></Field><label className="check"><input name="reminder" type="checkbox" defaultChecked={r.reminder!=null}/> Remind 10 minutes before</label></>}
    {(kind==='project'||kind==='category')&&<><Field label="Name"><input name="name" required defaultValue={r.name||''}/></Field><Field label="Color"><input type="color" name="color" defaultValue={r.color||'#9275ff'}/></Field></>}
    {kind==='project'&&<Field label="Description"><textarea name="description" defaultValue={r.description||''}/></Field>}
    {kind==='app'&&<><p className="muted">{r.name}</p><Field label="Category"><Choice name="category" rows={boot.categories} value={r.category_id}/></Field>
     <label className="check"><input type="checkbox" name="excluded" defaultChecked={!!r.excluded}/> Exclude from future tracking</label>
     <label className="check"><input type="checkbox" name="history"/> Apply category to existing sessions</label></>}
    {kind==='tracking'&&<>
     <p className="muted">GNOME needs the bundled sensor or ActivityWatch on Wayland. X11 uses xprop and optionally xprintidle.</p>
     <Field label="Source"><select name="source" defaultValue={boot.settings.source}><option value="auto">Automatic</option><option value="gnome">GNOME sensor</option><option value="activitywatch">ActivityWatch</option><option value="x11">X11</option></select></Field>
     <label className="check"><input name="tracking" type="checkbox" defaultChecked={boot.settings.tracking}/> Enable tracking</label>
     <label className="check"><input name="titles" type="checkbox" defaultChecked={boot.settings.title_tracking}/> Store window titles</label>
     <label className="check"><input name="web_tracking" type="checkbox" defaultChecked={boot.web_tracking}/> Collect browser page visits from ActivityWatch</label>
     <p className="muted">Web collection is separate and starts from the time you opt in. Query strings and fragments are discarded. Private signals and .onion domains are skipped when recognizable.</p>
     <Field label="Break reminder interval (minutes)"><input type="number" min="15" max="240" name="break" defaultValue={boot.settings.break_minutes} required/></Field>
     <p className="muted">Recognized Incognito, private or Tor windows suspend all collection. Detection depends on what your desktop sensor reports, so exclude a browser entirely for a stronger guarantee.</p></>}
    {kind==='focus'&&<Field label="Minutes"><input type="number" name="minutes" min="1" max="240" defaultValue="25" required/></Field>}
    {kind==='delete'&&<p>Delete {r.name||'this record'}? This cannot be undone.</p>}
    {kind==='deleteHistory'&&<><p>Only sessions fully inside this range will be removed.</p><Field label="From"><input name="start" type="datetime-local" required defaultValue={datetimeInput(monday())}/></Field><Field label="Until"><input name="end" type="datetime-local" required defaultValue={datetimeInput(Date.now()/1000)}/></Field></>}
    {kind==='feed'&&<><Field label="Calendar name"><input name="name" required/></Field><Field label="Calendar HTTPS iCalendar URL"><input name="url" type="password" required autoComplete="off"/></Field><p className="muted">Google Calendar, Outlook, Apple Calendar and many providers offer a private iCalendar subscription URL. Paste it here for read-only sync; the URL is saved locally and refreshed every 15 minutes while the app is open. Notion Calendar can be connected when its calendar is exposed through a subscribed ICS feed.</p></>}
    {error&&<p className="error">{error}</p>}
    <div className="modal-actions">{r.id&&['task','event','project'].includes(kind)&&<button type="button" className="danger" onClick={()=>perform(async()=>{if(!window.confirm('Delete this record permanently?'))throw new Error('Deletion cancelled');await run('delete',{table:kind==='task'?'tasks':kind==='event'?'events':'projects',id:r.id})})}><Trash2 size={15}/> Delete</button>}
     <span className="grow"/><button type="button" onClick={close}>Cancel</button><button className="primary" disabled={busy}>{busy?'Saving…':'Save'}</button></div>
   </form>}
  </div>
 </div>;
}
function Special(props:Props){
 if(props.kind==='document'||props.kind==='plan')return <BlocksEditor {...props}/>;
 if(props.kind==='dashboard')return <DashboardEditor {...props}/>;
 if(props.kind==='session')return <SessionEditor {...props}/>;
 if(props.kind==='assign')return <Assignments {...props}/>;
 return <AIEditor {...props}/>;
}
function BlocksEditor({kind,boot,run,close}:Props){
 const [blocks,setBlocks]=useState<Block[]>(()=>kind==='plan'?suggestTasks(boot.tasks,boot.events):[]);
 const [text,setText]=useState(''),[week,setWeek]=useState(dateInput(new Date(monday()*1000))),[weeks,setWeeks]=useState(1),[error,setError]=useState(''),[busy,setBusy]=useState(false);
 async function load(file?:File){
  if(!file)return;setError('');setBusy(true);
  try{if(file.size>10*1024*1024)throw new Error('Maximum file size is 10 MB');
   const bytes=Array.from(new Uint8Array(await file.arrayBuffer()));const r=await call<{text:string}>('document',{name:file.name,bytes});setText(r.text);
  }catch(e){setError(String(e))}finally{setBusy(false)}
 }
 async function parse(){
  setError('');try{const r=await call<{blocks:Block[]}>('timetable',{text,week:epoch(week+'T00:00')});setBlocks(r.blocks);if(!r.blocks.length)setError('No explicit day and time ranges found. Add blocks manually or edit the extracted text.')}catch(e){setError(String(e))}
 }
 function update(i:number,key:'title'|'start'|'end',v:string){setBlocks(old=>old.map((b,n)=>i===n?editBlock(b,key,v):b))}
 async function save(){
  setBusy(true);setError('');try{
   const items=repeatBlocks(blocks,weeks);
   if(!items.length||items.some(b=>!b.title.trim()||!Number.isFinite(b.start)||!Number.isFinite(b.end)||b.end<=b.start))throw new Error('Check all titles and times');
   await run('events_batch',{items});close();
  }catch(e){setError(String(e))}finally{setBusy(false)}
 }
 return <div className="form-stack">
  {kind==='document'&&<><div className="file-drop" onDragOver={e=>e.preventDefault()} onDrop={e=>{e.preventDefault();load(e.dataTransfer.files[0])}}>
   <Upload size={24}/><b>Drop a PDF or Word timetable</b><label className="button">Choose file<input type="file" hidden accept=".pdf,.docx" onChange={e=>load(e.target.files?.[0])}/></label></div>
   {text&&<Field label="Extracted text · editable"><textarea rows={5} value={text} onChange={e=>setText(e.target.value)}/></Field>}
   <Field label="Week beginning"><input type="date" value={week} onChange={e=>setWeek(e.target.value)}/></Field>
   <button disabled={!text||busy} onClick={parse}><FileText size={15}/> Find time blocks</button></>}
  <p className="muted">Review all proposed blocks before saving. Existing events are protected from overlaps.</p>
  {blocks.map((b,i)=><div className="block-edit" key={i}><Field label="Title"><input value={b.title} onChange={e=>update(i,'title',e.target.value)}/></Field>
   <div className="form-grid"><Field label="Start"><input type="datetime-local" value={datetimeInput(b.start)} onChange={e=>update(i,'start',e.target.value)}/></Field>
   <Field label="End"><input type="datetime-local" value={datetimeInput(b.end)} onChange={e=>update(i,'end',e.target.value)}/></Field></div>
   <button className="danger" onClick={()=>setBlocks(blocks.filter((_,n)=>n!==i))}><Trash2 size={14}/> Remove</button></div>)}
  <button onClick={()=>{const start=Math.floor(Date.now()/60000)*60;setBlocks([...blocks,{title:'',start,end:start+3600}])}}><Plus size={15}/> Add block</button>
  {kind==='document'&&<Field label="Repeat for weeks"><input type="number" min={1} max={52} value={weeks} onChange={e=>setWeeks(+e.target.value)}/></Field>}
  {error&&<p className="error">{error}</p>}<div className="modal-actions"><button onClick={close}>Cancel</button><button className="primary" disabled={busy||!blocks.length} onClick={save}>Add to calendar</button></div>
 </div>;
}
function SessionEditor({row,boot,run,close}:Props){
 const [r,setR]=useState<Row|null>(null),[error,setError]=useState('');
 useEffect(()=>{call<Row>('session_get',{id:row?.id}).then(setR).catch(e=>setError(String(e)))},[row?.id]);
 async function save(e:FormEvent<HTMLFormElement>){e.preventDefault();if(!r)return;const f=new FormData(e.currentTarget);
  try{await run('session_edit',{id:r.id,start:epoch(value(f,'start')),end:epoch(value(f,'end')),active:number(f,'active'),title:value(f,'window_title'),category_id:number(f,'category'),project_id:number(f,'project'),label_id:number(f,'label')});close()}catch(e){setError(String(e))}}
 if(!r)return <p>{error||'Loading session…'}</p>;
 return <form className="form-stack" onSubmit={save}><p className="muted">{r.name} · {r.title||r.source}</p>
  <div className="form-grid"><Field label="Start"><input required type="datetime-local" step="1" name="start" defaultValue={datetimeInput(r.start,true)}/></Field>
  <Field label="End"><input required type="datetime-local" step="1" name="end" defaultValue={datetimeInput(r.end,true)}/></Field></div>
  <Field label="Window title"><input name="window_title" defaultValue={r.title||''}/></Field>
  <Field label="Active seconds"><input required type="number" min={0} name="active" defaultValue={r.active}/></Field>
  <Field label="Category"><Choice name="category" rows={boot.categories} value={r.category_id}/></Field>
  <Field label="Project"><Choice name="project" rows={boot.projects} value={r.project_id}/></Field>
  <Field label="Activity label"><Choice name="label" rows={boot.labels} value={r.label_id} empty="Unclassified"/></Field>
  {error&&<p className="error">{error}</p>}<div className="modal-actions"><button type="button" className="danger" onClick={async()=>{if(window.confirm('Delete this session?')){try{await run('delete',{table:'sessions',id:r.id});close()}catch(e){setError(String(e))}}}}>Delete</button><span className="grow"/><button className="primary">Save</button></div>
 </form>;
}
function Assignments({row,boot,run,close}:Props){
 const [chosen,setChosen]=useState<number[]>(()=>boot.assignments.filter(a=>a.project_id===row?.id).map(a=>a.app_id)),[error,setError]=useState('');
 async function save(){try{
  for(const app of boot.apps){const before=boot.assignments.some(a=>a.project_id===row?.id&&a.app_id===app.id),after=chosen.includes(app.id);if(before!==after)await run('project_assign',{app_id:app.id,project_id:row?.id,assigned:after})}
  close();
 }catch(e){setError(String(e))}}
 return <div className="form-stack"><p className="muted">Assign applications to {row?.name}. Future sessions are assigned automatically when an app has one project.</p>
 {boot.apps.map(a=><label className="check" key={a.id}><input type="checkbox" checked={chosen.includes(a.id)} onChange={e=>setChosen(e.target.checked?[...chosen,a.id]:chosen.filter(id=>id!==a.id))}/>{a.name}</label>)}
 {!boot.apps.length&&<p>Track an application first.</p>}{error&&<p className="error">{error}</p>}<button className="primary" onClick={save}>Save assignments</button></div>;
}
function DashboardEditor({row,boot,run,close}:Props){
 let initial:Dashboard={widgets:[]};try{if(row?.config)initial=JSON.parse(row.config)}catch{}
 const [name,setName]=useState(row?.name||''),[widgets,setWidgets]=useState<Widget[]>(initial.widgets||[]),[error,setError]=useState('');
 function change(i:number,p:Partial<Widget>){setWidgets(old=>old.map((w,n)=>n===i?{...w,...p}:w))}
 function move(i:number,delta:number){setWidgets(old=>{const a=[...old],j=i+delta;if(j<0||j>=a.length)return a;[a[i],a[j]]=[a[j],a[i]];return a})}
 async function save(e:FormEvent){e.preventDefault();try{await run('dashboard_save',{id:row?.id,name,config:{widgets}});close()}catch(e){setError(String(e))}}
 return <form onSubmit={save} className="form-stack"><Field label="Dashboard name"><input required value={name} onChange={e=>setName(e.target.value)}/></Field>
 {widgets.map((w,i)=><div className="block-edit" key={w.id}><div className="toolbar"><b>Widget {i+1}</b><span className="grow"/>
  <button type="button" onClick={()=>move(i,-1)} aria-label="Move up"><ArrowUp size={15}/></button><button type="button" onClick={()=>move(i,1)} aria-label="Move down"><ArrowDown size={15}/></button>
  <button type="button" onClick={()=>setWidgets(widgets.filter((_,n)=>n!==i))} aria-label="Remove widget"><Trash2 size={15}/></button></div>
  <Field label="Title"><input required value={w.title} onChange={e=>change(i,{title:e.target.value})}/></Field>
  <Field label="Chart type"><select value={w.type} onChange={e=>change(i,{type:e.target.value as Widget['type']})}>{['donut','nested','bar','stacked','line','area','table'].map(t=><option key={t}>{t}</option>)}</select></Field>
  {(['apps','projects','categories'] as const).map((k,n)=><Field label={k+' · select multiple or leave empty for all'} key={k}><select multiple size={4} value={w[k]?.map(String)||[]} onChange={e=>change(i,{[k]:Array.from(e.target.selectedOptions,o=>+o.value)})}>{[boot.apps,boot.projects,boot.categories][n].map(a=><option key={a.id} value={a.id}>{a.name}</option>)}</select></Field>)}
  <Field label="Date range"><select value={w.preset||''} onChange={e=>change(i,{preset:(e.target.value||undefined) as Preset|undefined,...(e.target.value==='Custom range'&&!w.custom?{custom:[dateInput(new Date()),dateInput(new Date())] as [string,string]}:{})})}><option value="">Global</option>{presets.map(p=><option key={p}>{p}</option>)}</select></Field>
  {w.preset==='Custom range'&&<div className="form-grid">{[0,1].map(n=><Field label={n?'Through':'From'} key={n}><input required type="date" value={w.custom?.[n]||dateInput(new Date())} onChange={e=>{const v:[string,string]=w.custom||[dateInput(new Date()),dateInput(new Date())];v[n]=e.target.value;change(i,{custom:[...v]})}}/></Field>)}</div>}
 </div>)}
 <button type="button" onClick={()=>setWidgets([...widgets,{id:crypto.randomUUID(),title:'Activity',type:'stacked'}])}><Plus size={15}/> Add widget</button>
 {error&&<p className="error">{error}</p>}<div className="modal-actions"><button type="button" onClick={close}>Cancel</button><button className="primary">Save dashboard</button></div></form>;
}
function AIEditor({boot,run}:Props){
 const [provider,setProvider]=useState('ollama'),[model,setModel]=useState(''),[url,setUrl]=useState('http://127.0.0.1:11434'),[key,setKey]=useState(''),[consent,setConsent]=useState(false),[prompt,setPrompt]=useState(''),[answer,setAnswer]=useState(''),[error,setError]=useState(''),[busy,setBusy]=useState(false),[saved,setSaved]=useState(false);
 const hosted=provider==='openai'||provider==='anthropic';
 async function ask(){setBusy(true);setError('');setSaved(false);try{const r=await call<{text:string}>('ai',{provider,model,url,key,consent,prompt});setAnswer(r.text)}catch(e){setError(String(e))}finally{setBusy(false)}}
 async function saveTask(){const title=answer.split(/\n|[.!?]/).map(s=>s.replace(/^[-*#\d. ]+/, '').trim()).find(Boolean)?.slice(0,120)||'AI suggested task';try{await run('task_save',{title,notes:answer,priority:'Normal',done:false});setSaved(true)}catch(e){setError(String(e))}}
 return <div className="form-stack"><p className="muted">Choose a model and send only the text you enter. Suggestions are never applied automatically.</p>
  <Field label="Provider"><select value={provider} onChange={e=>{setProvider(e.target.value);setConsent(false);setKey('');setUrl(e.target.value==='llama.cpp'?'http://127.0.0.1:8080':'http://127.0.0.1:11434')}}>{['ollama','llama.cpp','openai','anthropic'].map(p=><option key={p}>{p}</option>)}</select></Field>
  <Field label="Model name"><input value={model} onChange={e=>setModel(e.target.value)} placeholder="Model identifier"/></Field>
  {hosted?<><Field label="API key · session only"><input type="password" value={key} onChange={e=>setKey(e.target.value)}/></Field><label className="check"><input type="checkbox" checked={consent} onChange={e=>setConsent(e.target.checked)}/><ShieldCheck size={15}/> Allow sending this prompt to the hosted provider</label><p className="muted">OpenAI uses its Chat Completions API; Anthropic uses its Messages API. Your key is held only for this app session.</p></>:
  <><Field label="Local server URL"><input value={url} onChange={e=>setUrl(e.target.value)}/></Field><p className="muted">Ollama: start the local server and enter a model installed with ollama. llama.cpp: use its local OpenAI-compatible server URL and model name. Prompts stay on this computer.</p></>}
  <Field label="Prompt"><textarea rows={5} value={prompt} onChange={e=>setPrompt(e.target.value)} placeholder="Help organize my tasks…"/></Field>
  <button onClick={()=>setPrompt(boot.tasks.filter(t=>!t.done).map(t=>`${t.title} · ${t.priority}`).join('\n'))}>Insert unfinished task titles</button>
  <button className="primary" disabled={busy||!model||!prompt||(hosted&&!consent)} onClick={ask}>{busy?'Thinking…':'Send prompt'}</button>
  {error&&<p className="error">{error}</p>}{answer&&<><textarea rows={8} readOnly value={answer}/><div className="toolbar"><button onClick={saveTask} disabled={saved}>{saved?'Added to planner':'Add response as task'}</button><span className="muted">Review first; nothing is added until you click.</span></div></>}
 </div>;
}
