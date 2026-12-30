import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import ts from 'typescript';
const compile = path => ts.transpileModule(fs.readFileSync(new URL(path,import.meta.url),'utf8'),{
 compilerOptions:{module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022}
}).outputText;
const url = s => 'data:text/javascript;base64,'+Buffer.from(s).toString('base64');
const rangeUrl=url(compile('../src/range.ts'));
const range=await import(rangeUrl);
const planning=await import(url(compile('../src/planning.ts').replace("'./range'",JSON.stringify(rangeUrl))));
test('date presets include the correct local days',()=>{
 const now=new Date(2026,11,29,12,30);
 const r=range.rangeFor('Last 7 days',undefined,now);
 assert.equal(range.dateInput(new Date(r.start*1000)),'2026-12-23');
 assert.equal(range.dateInput(new Date(range.rangeFor('Yesterday',undefined,now).start*1000)),'2026-12-28');
 const c=range.rangeFor('Custom range',['2026-12-01','2026-12-03'],now);
 assert.equal(range.dateInput(new Date(c.end*1000)),'2026-12-04');
});
test('task suggestions avoid existing events',()=>{
 const now=new Date(2026,11,29,9,0);
 const start=+now/1000;
 const blocks=planning.suggestTasks([{title:'Work',priority:'High'}],[{start,end:start+3600}],now);
 assert.equal(blocks.length,1);assert.ok(blocks[0].start>=start+3600);
});
test('weekly repeats preserve local wall time',()=>{
 const start=+new Date(2026,11,29,9)/1000;
 const blocks=planning.repeatBlocks([{title:'Class',start,end:start+3600}],3);
 assert.equal(blocks.length,3);assert.equal(new Date(blocks[2].start*1000).getHours(),9);
});
