export type Row = Record<string, any>;
export type Preset = 'Today'|'Yesterday'|'Last 7 days'|'Last 30 days'|'Last 90 days'|'Last year'|'All time'|'Custom range';
export type Range = {start:number;end:number};
export type Filter = Range & {app?:number;project?:number;category?:number};
export type Group = {id:number;name:string;seconds:number;color?:string;category?:string};
export type Day = {active:number;coding:number;gaming:number;other:number;productive:number};
export type Overview = {
 totals:{active:number;coding:number;gaming:number;productive:number;focused:number;idle:number};
 productivity:number;focus:number;days:Record<string,Day>;apps:Group[];categories:Group[];
 projects:Group[];labels:Group[];nested:Group[];recent:Row[];
};
export type Bootstrap = {
 apps:Row[];categories:Row[];projects:Row[];assignments:Row[];labels:Row[];tasks:Row[];
 events:Row[];feeds:Row[];focus:Row[];run:Row[];notices:Row[];dashboards:Row[];steam:Row[];
 web_tracking:boolean;settings:{tracking:boolean;source:string;title_tracking:boolean;break_minutes:string;idle_seconds:string;daily_focus_goal:number;background_service:boolean;autostart:boolean};
 status:string;
};
export type Widget = {id:string;title:string;type:'donut'|'nested'|'bar'|'stacked'|'line'|'area'|'table';app?:number;project?:number;category?:number;apps?:number[];projects?:number[];categories?:number[];custom?:[string,string];preset?:Preset};
export type Dashboard = {widgets:Widget[]};
