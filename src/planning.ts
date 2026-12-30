import { datetimeInput,epoch } from './range';
import type { Row } from './types';
export type Block={title:string;start:number;end:number};
export function monday(now=new Date()):number {
 const d=new Date(now);d.setHours(0,0,0,0);d.setDate(d.getDate()-((d.getDay()+6)%7));return Math.floor(+d/1000);
}
export function repeatBlocks(blocks:Block[],weeks:number):Block[]{
 const out:Block[]=[];
 for(let i=0;i<Math.min(52,Math.max(1,weeks));i++)for(const b of blocks){
  const a=new Date(b.start*1000),z=new Date(b.end*1000);a.setDate(a.getDate()+7*i);z.setDate(z.getDate()+7*i);
  out.push({title:b.title,start:Math.floor(+a/1000),end:Math.floor(+z/1000)});
 }return out;
}
export function suggestTasks(tasks:Row[],events:Row[],now=new Date()):Block[]{
 const used=events.map(e=>({start:+e.start,end:+e.end}));const out:Block[]=[];
 const cursor=new Date(now);cursor.setMinutes(Math.ceil(cursor.getMinutes()/30)*30,0,0);
 const sorted=tasks.filter(t=>!t.done).sort((a,b)=>(a.due||Infinity)-(b.due||Infinity)||({High:0,Normal:1,Low:2}[a.priority as 'High']??1)-({High:0,Normal:1,Low:2}[b.priority as 'High']??1));
 for(const task of sorted){
  for(let attempt=0;attempt<48*14;attempt++){
   if(cursor.getDay()===0||cursor.getDay()===6||cursor.getHours()>=17){cursor.setDate(cursor.getDate()+1);cursor.setHours(9,0,0,0);continue}
   if(cursor.getHours()<9)cursor.setHours(9,0,0,0);
   const start=Math.floor(+cursor/1000),end=start+1800;
   if(!used.some(e=>e.start<end&&e.end>start)){
    const b={title:task.title,start,end};out.push(b);used.push(b);cursor.setTime(end*1000);break;
   }cursor.setTime(end*1000);
  }
 }return out;
}
export function editBlock(b:Block,field:'title'|'start'|'end',value:string):Block{
 return {...b,[field]:field==='title'?value:epoch(value)};
}
export const blockInput=(s:number)=>datetimeInput(s);
