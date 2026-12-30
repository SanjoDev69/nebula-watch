import type { ReactNode } from 'react';
import { ArrowUpRight, Inbox } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import type { Group } from './types';
import { duration } from './range';
export function Panel({title,subtitle,action,children,className=''}:{title:string;subtitle?:string;action?:ReactNode;children:ReactNode;className?:string}){
 return <section className={'panel '+className}><div className="panel-head"><div><h2>{title}</h2>{subtitle&&<p>{subtitle}</p>}</div>{action}</div>{children}</section>;
}
export function Empty({text='No activity in this range yet.',action}:{text?:string;action?:ReactNode}){
 return <div className="empty"><Inbox size={22}/><span>{text}</span>{action}</div>;
}
export function IconBox({icon:Icon,color='violet'}:{icon:LucideIcon;color?:string}){
 return <span className={'icon-box '+color}><Icon size={21} strokeWidth={2}/></span>;
}
export function Legend({data}:{data:Group[]}){
 return <div className="legend">{data.slice(0,7).map((d,i)=><div className="legend-row" key={d.id??i}><span className="dot" style={{background:d.color||'#8d75ff'}}/><span className="grow">{d.name}</span><b>{duration(d.seconds,true)}</b></div>)}</div>;
}
export function LinkButton({children,onClick}:{children:ReactNode;onClick:()=>void}){
 return <button className="link-btn" onClick={onClick}>{children}<ArrowUpRight size={14}/></button>;
}
export function BarList({data,onClick}:{data:Group[];onClick?:(id:number)=>void}){
 const max=Math.max(1,...data.map(d=>d.seconds));
 return <div className="bar-list">{data.slice(0,6).map((d,i)=><button className="bar-item" key={d.id} onClick={()=>onClick?.(d.id)}>
  <span className="app-glyph" style={{'--accent':d.color||'#8672ff'} as React.CSSProperties}>{d.name.slice(0,1).toUpperCase()}</span>
  <span className="grow"><span className="bar-name">{d.name}</span><span className="bar-track"><i style={{width:100*d.seconds/max+'%',background:d.color||['#7468ff','#a25fff','#35b9d9'][i%3]}}/></span></span>
  <b>{duration(d.seconds,true)}</b></button>)}</div>;
}
