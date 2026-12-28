import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile,mkdtemp,rm} from 'node:fs/promises';
import {createServer} from 'node:http';
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const run=promisify(execFile);
const root=resolve(process.env.ATTO_QUIZ_STATIC_ROOT||fileURLToPath(new URL('../../',import.meta.url)));
const driver=`
try {
 const $=id=>document.getElementById(id);
 const check=(v,m)=>{if(!v)throw Error(m)};
 const count=Number($('bar').max);
 check(count===50,'question count');
 check(new Set(questions.map(q=>q[0])).size===count,'unique questions');
 $('check').click();check($('feedback').textContent.includes('Choose'),'empty answer');
 for(let n=0;n<count;n++){
  check($('progress').textContent==='Question '+(n+1)+' of '+count,'progress');
  $('hint-box').open=true;check($('clue').textContent.length>0,'hint');
  const inputs=[...$('options').querySelectorAll('input')];
  check(inputs.length===questions[n][1].length,'all options rendered');
  if(questions[n][1].length===10)check($('difficulty').textContent==='Advanced','advanced difficulty follows question');
  for(const input of inputs)if(questions[n][2].includes(Number(input.value)))input.click();
  $('check').click();check($('feedback').textContent.startsWith('Correct!'),'score '+n);
  check(!$('explanation-box').hidden&&$('explanation').textContent.length>0,'explanation');
  if(questions[n][0].includes('define serial actor')||questions[n][0].includes('single-thread affinity'))check(!$('actor-diagram').hidden,'actor diagram');
  if(questions[n][0].startsWith('What does rebind'))check(!$('rebind-diagram').hidden,'rebind diagram');
  $('next').click();
 }
 check(!$('result').hidden&&$('score').textContent.includes(count+' / '+count),'final score');
 $('retry').click();check(!$('game').hidden&&$('bar').value===0,'restart');
 document.body.dataset.quizTest='PASS';
}catch(e){document.body.dataset.quizTest='FAIL';document.body.append(document.createTextNode(e.stack));}
`;
test('Chromium completes quiz, checks hints, diagrams, scoring and restart',async t=>{
 const files=new Map();
 for(const [path,type] of [['quiz/index.html','text/html'],['quiz/quiz.js','text/javascript'],['quiz/quiz.css','text/css'],['quiz/actor-execution.svg','image/svg+xml'],['quiz/rebind.svg','image/svg+xml'],['assets/site.css','text/css']]){
  let bytes=await readFile(join(root,path));
  if(path==='quiz/index.html')bytes=Buffer.from(bytes.toString().replace('</body>','<script defer src="driver.js"></script></body>'));
  files.set('/'+path,[bytes,type]);
 }
 files.set('/quiz/driver.js',[driver,'text/javascript']);
 const server=createServer((req,res)=>{
  const path=new URL(req.url,'http://localhost').pathname;
  const item=files.get(path==='/quiz/'?'/quiz/index.html':path);
  if(!item){res.writeHead(404);res.end();return;}
  res.writeHead(200,{'Content-Type':item[1]});res.end(item[0]);
 });
 await new Promise((ok,fail)=>{server.once('error',fail);server.listen(0,'127.0.0.1',ok)});
 t.after(()=>new Promise(ok=>server.close(ok)));
 const profile=await mkdtemp(join(tmpdir(),'atto-quiz-'));
 try{
  const {stdout}=await run(process.env.CHROME_BIN||'google-chrome',['--headless','--no-sandbox','--disable-dev-shm-usage','--disable-background-networking','--user-data-dir='+profile,'--dump-dom','http://127.0.0.1:'+server.address().port+'/quiz/'],{timeout:30000,maxBuffer:1024*1024});
  assert.match(stdout,/data-quiz-test="PASS"/,stdout.slice(-3000));
 }finally{await rm(profile,{recursive:true,force:true})}
});
