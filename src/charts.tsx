import { useEffect, useRef, useMemo } from 'react';
import * as echarts from 'echarts/core';
import { BarChart, LineChart, PieChart } from 'echarts/charts';
import { GridComponent, TooltipComponent } from 'echarts/components';
import { CanvasRenderer } from 'echarts/renderers';
import type { EChartsCoreOption } from 'echarts/core';
echarts.use([BarChart, LineChart, PieChart, GridComponent, TooltipComponent, CanvasRenderer]);
type EChartsOption = EChartsCoreOption;
import type { Overview, Range, Group } from './types';
import { duration, localDate, dateInput } from './range';
export const palette=['#7767ff','#a35dff','#e75ba7','#21c6b0','#3a9efc','#e9a648','#8994b2'];
export function Chart({option,height=230}:{option:EChartsOption;height?:number}) {
 const el=useRef<HTMLDivElement>(null);
 const chart=useRef<echarts.ECharts|null>(null);
 useEffect(()=>{
  if(!el.current)return;
  const instance=echarts.init(el.current,undefined,{renderer:'canvas'});chart.current=instance;
  const observer=new ResizeObserver(()=>instance.resize());observer.observe(el.current);
  return()=>{observer.disconnect();instance.dispose();chart.current=null};
 },[]);
 useEffect(()=>{chart.current?.setOption(option,true)},[option]);
 return <div ref={el} role="img" aria-label="Activity chart" style={{width:'100%',height}}/>;
}
const base:EChartsOption={
 animationDuration:450,backgroundColor:'transparent',
 textStyle:{fontFamily:'Inter, ui-sans-serif, system-ui, sans-serif',color:'#a3acc9'},
 tooltip:{trigger:'item',backgroundColor:'#1d2440',borderColor:'#394265',textStyle:{color:'#f3f4ff'}},
};
export function Donut({data,nested=false,detail=[]}:{data:Group[];nested?:boolean;detail?:Overview['nested']}) {
 const option=useMemo<EChartsOption>(()=>{
  const series:any[]=[{type:'pie',radius:nested?['38%','58%']:['49%','75%'],center:['50%','50%'],label:{show:false},itemStyle:{borderColor:'#151a2e',borderWidth:3,borderRadius:4},
    data:data.map((d,i)=>({name:d.name,value:d.seconds,itemStyle:{color:d.color||palette[i%palette.length]}}))}];
  if(nested)series.push({type:'pie',radius:['61%','86%'],center:['50%','50%'],label:{show:false},itemStyle:{borderColor:'#151a2e',borderWidth:2},
   data:data.flatMap((cat,i)=>detail.filter(d=>d.category===cat.name).map((d,j)=>({name:d.name+' · '+cat.name,value:d.seconds,itemStyle:{color:cat.color||palette[i%palette.length],opacity:Math.max(.5,1-j*.14)}})))});
  return {...base,series} as EChartsOption;
 },[data,nested,detail]);
 const total=data.reduce((n,d)=>n+d.seconds,0);
 return <div className="donut-wrap"><Chart option={option} height={205}/><div className="donut-center"><strong>{duration(total)}</strong><span>Tracked</span></div></div>;
}
function points(data:Overview['days'],range:Range,bucket:'day'|'week'|'month'|'year'){
 if(bucket!=='day'){
  const map=new Map<string,{active:number;coding:number;gaming:number;other:number}>();
  for(const [day,v] of Object.entries(data).sort(([a],[b])=>a.localeCompare(b))){
   const d=localDate(day);if(bucket==='week')d.setDate(d.getDate()-((d.getDay()+6)%7));
   const key=bucket==='week'?dateInput(d):bucket==='month'?day.slice(0,7):day.slice(0,4);
   const x=map.get(key)||{active:0,coding:0,gaming:0,other:0};
   x.active+=v.active;x.coding+=v.coding;x.gaming+=v.gaming;x.other+=v.other;map.set(key,x);
  }
  return [...map.entries()];
 }
 const entries=Object.entries(data).sort(([a],[b])=>a.localeCompare(b));
 const days=(range.end-range.start)/86400;
 if(days>100){
  const map=new Map<string,{active:number;coding:number;gaming:number;other:number}>();
  for(const [d,v] of entries){const k=days>1100?d.slice(0,4):d.slice(0,7);const x=map.get(k)||{active:0,coding:0,gaming:0,other:0};x.active+=v.active;x.coding+=v.coding;x.gaming+=v.gaming;x.other+=v.other;map.set(k,x);}
  return [...map.entries()];
 }
 const out:[string,{active:number;coding:number;gaming:number;other:number}][]=[];
 const d=new Date(range.start*1000);d.setHours(0,0,0,0);
 while(+d/1000<range.end&&out.length<102){const key=[d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-');
  out.push([d.toLocaleDateString([],{month:'short',day:'numeric'}),data[key]||{active:0,coding:0,gaming:0,other:0}]);d.setDate(d.getDate()+1);}
 return out;
}
export function ActivityChart({data,range,mode='stacked',height=220,bucket='day'}:{data:Overview['days'];range:Range;mode?:'stacked'|'bar'|'line'|'area';height?:number;bucket?:'day'|'week'|'month'|'year'}){
 const option=useMemo<EChartsOption>(()=>{
  const p=points(data,range,bucket),colors=['#7181ff','#a65cff','#495579'];
  const keys=['coding','gaming','other'] as const;
  const series:any[]=mode==='bar'?[{type:'bar',name:'Active',data:p.map(([,v])=>+(v.active/3600).toFixed(3)),itemStyle:{color:colors[0],borderRadius:[4,4,0,0]},barMaxWidth:24}]:
   keys.map((k,i)=>({name:['Coding','Gaming','Other'][i],type:mode==='stacked'?'bar':'line',stack:mode==='stacked'?'total':undefined,
    smooth:mode!=='stacked',showSymbol:false,barMaxWidth:24,itemStyle:{color:colors[i],borderRadius:mode==='stacked'?[3,3,0,0]:0},
    areaStyle:mode==='area'?{opacity:.18}:undefined,data:p.map(([,v])=>+(v[k]/3600).toFixed(3))}));
  return {...base,tooltip:{...base.tooltip as object,trigger:'axis'},grid:{left:38,right:12,top:12,bottom:30},
   xAxis:{type:'category',data:p.map(([k])=>k),axisLine:{lineStyle:{color:'#323a57'}},axisLabel:{color:'#929bb9',fontSize:10,hideOverlap:true},axisTick:{show:false}},
   yAxis:{type:'value',axisLabel:{formatter:'{value}h',color:'#8993b0',fontSize:10},splitLine:{lineStyle:{color:'#282f49',type:'dashed'}}},series} as EChartsOption;
 },[data,range.start,range.end,mode,bucket]);
 return <Chart option={option} height={height}/>;
}
export function Spark({values,color}:{values:number[];color:string}){
 const max=Math.max(1,...values),a=values.length>1?values:[0,0];
 const pts=a.map((v,i)=>[i*100/(a.length-1),31-(v/max)*27]);
 const path=pts.map(([x,y],i)=>(i?'L':'M')+x.toFixed(2)+' '+y.toFixed(2)).join(' ');
 return <svg className="spark" viewBox="0 0 100 36" preserveAspectRatio="none" aria-hidden="true"><path d={path+' L100 36 L0 36 Z'} fill={color} opacity=".13"/><path d={path} fill="none" stroke={color} strokeWidth="1.5" vectorEffect="non-scaling-stroke"/></svg>;
}
