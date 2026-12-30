import type { Preset, Range } from './types';
export const presets:Preset[] = ['Today','Yesterday','Last 7 days','Last 30 days','Last 90 days','Last year','All time','Custom range'];
export function dateInput(d:Date):string {
 return [d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-');
}
export function localDate(s:string):Date { const [y,m,d]=s.split('-').map(Number); return new Date(y,m-1,d); }
export function rangeFor(p:Preset,custom?:[string,string],now=new Date()):Range {
 const day=new Date(now.getFullYear(),now.getMonth(),now.getDate());
 const offset=(n:number)=>{const d=new Date(day);d.setDate(d.getDate()+n);return Math.floor(+d/1000)};
 const end=Math.floor(+now/1000)+1;
 if(p==='Today')return {start:+day/1000,end};
 if(p==='Yesterday')return {start:offset(-1),end:offset(0)};
 if(p==='Last year')return {start:+new Date(now.getFullYear()-1,0,1)/1000,end:+new Date(now.getFullYear(),0,1)/1000};
 if(p==='All time')return {start:0,end};
 if(p==='Custom range'&&custom){const a=localDate(custom[0]);const b=localDate(custom[1]);b.setDate(b.getDate()+1);return {start:+a/1000,end:+b/1000};}
 const n=p==='Last 30 days'?30:p==='Last 90 days'?90:7;
 return {start:offset(1-n),end};
}
export function duration(s:number,compact=false):string {
 const m=Math.max(0,Math.floor(s/60)),h=Math.floor(m/60),min=m%60;
 if(m===0)return s>0&&!compact?'<1m':'0m';
 return h?`${h}h ${String(min).padStart(2,'0')}m`:`${min}m`;
}
export function stamp(s:number):string {return new Date(s*1000).toLocaleString([], {month:'short',day:'numeric',hour:'numeric',minute:'2-digit'});}
export function datetimeInput(s:number,seconds=false):string {
 const d=new Date(s*1000);return dateInput(d)+'T'+String(d.getHours()).padStart(2,'0')+':'+String(d.getMinutes()).padStart(2,'0')+(seconds?':'+String(d.getSeconds()).padStart(2,'0'):'');
}
export function epoch(s:string):number{return Math.floor(+new Date(s)/1000);}
export function compare(current:number,previous:number):string {
 if(previous<=0)return 'No prior data';
 const n=Math.round((current-previous)/previous*100);return (n>0?'+':'')+n+'% vs prior';
}
