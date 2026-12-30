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
 check(count>=174&&count===questions.length,'question count');
 check(document.querySelector('#welcome > p:not(.eyebrow)').textContent.startsWith(count+' questions'),'advertised question count');
 check(!$('welcome').hidden&&$('game').hidden,'welcome before play');
 $('start').click();
 check($('welcome').hidden&&!$('game').hidden,'start opens quiz');
 check(new Set(questions.map(q=>q[0])).size===count,'unique questions');
 const tiers=['Easy','Intermediate','Advanced'];
 const checkTierOrder=()=>{let last=0;for(const q of questions){const tier=difficultyByQuestion.get(q[0]),rank=tiers.indexOf(tier);check(rank>=last,'question difficulty order');last=rank;}check(new Set(questions.map(q=>difficultyByQuestion.get(q[0]))).size===tiers.length,'all difficulty tiers present');};
 checkTierOrder();
 check(getComputedStyle(document.body).backgroundColor==='rgb(43, 49, 57)','dark gray page background');
 check(parseFloat(getComputedStyle(document.querySelector('.quiz')).fontSize)>=18,'larger default quiz text');
 for(const q of questions){check(q.length===5&&q[2].length>0&&new Set(q[2]).size===q[2].length&&q[2].every(x=>Number.isInteger(x)&&x>=0&&x<q[1].length),'valid answer indices');}
 for(const key of Object.keys(explanationDiagrams))check(questions.some(q=>q[0]===key),'diagram has question');
 $('check').click();check($('feedback').textContent.includes('Choose'),'empty answer');
 check($('back').disabled,'first back disabled');
 for(let n=0;n<count;n++){
  check($('progress').textContent==='Question '+(n+1)+' of '+count,'progress');
  $('hint-box').open=true;check($('clue').textContent.length>0,'hint');
  const sample=hintSamples.find(([pattern])=>pattern.test(questions[n][0]))?.[1];
  check($('hint-code').hidden===!sample,'hint sample visibility');
  if(sample){check($('hint-code').textContent===sample,'hint sample content');check($('hint-code').querySelector('.syntax-keyword'),'hint syntax highlighting');}
  const inputs=[...$('options').querySelectorAll('input')];
  if(questions[n][0].includes('checkpoint!'))check([...$('question').querySelectorAll('code')].some(x=>x.textContent==='checkpoint!'),'inline code checkpoint');
  if(questions[n][1].some(x=>x.includes('.attoi')))check([...$('options').querySelectorAll('code')].some(x=>x.textContent==='.attoi'),'inline code attoi option');
  if(questions[n][1].some(x=>x.includes('set p <- bob;')))check([...$('options').querySelectorAll('code')].some(x=>x.textContent==='set p <- bob;'),'inline code rebind arrow');
  check(inputs.length===questions[n][1].length,'all options rendered');
  check($('difficulty').textContent==='Level: '+difficultyLabels[difficultyByQuestion.get(questions[n][0])],'difficulty follows question');
  // Ten-option questions occur at multiple difficulty levels.
  if(difficultyByQuestion.get(questions[n][0])==='Advanced'){
   check($('difficulty').textContent==='Level: Hard / Advanced / Difficult','advanced difficulty follows question');
   check($('difficulty').querySelector('.level-advanced'),'advanced difficulty styling');
  }
  for(const input of inputs)if(questions[n][2].includes(Number(input.value)))input.click();
  $('check').click();check($('feedback').textContent.startsWith('Correct!'),'score '+n);
  check(!$('explanation-box').hidden&&$('explanation').textContent.length>0,'explanation');
  if(questions[n][0].includes('define serial actor')||questions[n][0].includes('single-thread affinity'))check(!$('actor-diagram').hidden,'actor diagram');
  $('explanation-box').open=true;
  const prompt=questions[n][0],diagram=explanationDiagrams[prompt];
  const graphic=prompt.startsWith('If a checkout actor spawns')?'spawn-map':
    prompt==='What are the five correctness-by-construction pillars?'?'pillar-map':
    prompt==='Is a separate actor heap by itself a security sandbox?'?'tenant-security-diagram':
    diagram?.startsWith('| ')?'placement-tables':diagram?.startsWith('- ')?'supervision-tree':null;
  if(graphic)check($(graphic)&&!$(graphic).hidden,'missing '+graphic);
  check($('text-diagram').hidden===(!diagram||!!graphic),'diagram visibility');
  if(diagram)check($('text-diagram').textContent===diagram,'diagram content');
  if(questions[n][0].startsWith('What does rebind'))check(!$('rebind-diagram').hidden,'rebind diagram');
  if(n===0){check(!$('edit').hidden,'edit available');$('edit').click();check(!$('check').disabled&&$('edit').hidden&&$('next').hidden,'editing unlocks');check([...$('options').querySelectorAll('input:checked')].length===questions[n][2].length,'edit preserves selections');$('check').click();check($('feedback').textContent.startsWith('Correct!'),'recheck correct');}
  const order=inputs.map(x=>x.value).join(',');
  $('next').click();
  if(n===0){$('back').click();check($('feedback').textContent.startsWith('Correct!'),'back restores feedback');check([...$('options').querySelectorAll('input')].map(x=>x.value).join(',')===order,'back preserves order');check($('check').disabled,'no double scoring');$('next').click();}
 }
 check(!$('result').hidden&&$('score').textContent.includes(count+' / '+count),'final score');
 const beforeRetry=questions.map(q=>q[0]).join('|'),random=Math.random;
 Math.random=()=>0;$('retry').click();Math.random=random;
 check(!$('welcome').hidden&&$('game').hidden,'retry returns to welcome');
 $('start').click();
 check(!$('game').hidden&&$('bar').value===0,'restart');
 checkTierOrder();
 check(questions.map(q=>q[0]).join('|')!==beforeRetry,'retry reshuffles within tiers');
 const partial=questions.findIndex(q=>q[2].length>=2&&q[2].length<q[1].length);
 check(partial>=0,'partial fixture');
 for(let n=0;n<=partial;n++){const inputs=[...$('options').querySelectorAll('input')],correct=questions[n][2];if(n===partial){inputs.find(x=>correct.includes(Number(x.value))).click();inputs.find(x=>!correct.includes(Number(x.value))).click();$('check').click();check($('feedback').classList.contains('feedback-partial'),'orange partial');check($('options').querySelector('.choice-wrong .choice-text'),'wrong squiggle target');check($('options').querySelector('.choice-missed'),'missed answer');$('edit').click();for(const x of $('options').querySelectorAll('input'))if(x.checked!==correct.includes(Number(x.value)))x.click();$('check').click();check($('feedback').textContent.startsWith('Correct!'),'partial corrected');break;}for(const x of inputs)if(correct.includes(Number(x.value)))x.click();$('check').click();$('next').click();}
 document.body.dataset.quizTest='PASS';
}catch(e){document.body.dataset.quizTest='FAIL';document.body.append(document.createTextNode(e.stack));}
`;
test('Chromium completes quiz, checks hints, diagrams, scoring and restart',async t=>{
 const files=new Map();
 for(const [path,type] of [['quiz/index.html','text/html'],['quiz/quiz.js','text/javascript'],['quiz/quiz.css','text/css'],['quiz/actor-execution.svg','image/svg+xml'],['quiz/tenant-security.svg','image/svg+xml'],['quiz/rebind.svg','image/svg+xml'],['assets/site.css','text/css']]){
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
