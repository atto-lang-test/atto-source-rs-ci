// Run with Playwright and a local server serving the repository root.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH});
try {
 for(const width of [360, 1200]){
  const page=await browser.newPage({viewport:{width,height:840}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto(new URL('/quiz/',process.env.QUIZ_ORIGIN || 'http://127.0.0.1:8173').href);
  const levels=await page.evaluate(()=>{
   const order=questions.map(q=>difficultyOrder.indexOf(difficultyByQuestion.get(q[0])));
   const samples=[0,1,2].map(n=>{
    i=n===2?questions.findIndex(q=>q[0].includes('serial actor execution and single-thread affinity')):order.indexOf(n);
    show();
    const label=document.querySelector('#difficulty span');
    return [label.textContent,getComputedStyle(label).color];
   });
   history.clear(); // Discard answer orders from the tier samples before reordering.
   i=0;
   return {order,samples,gpu:difficultyByQuestion.get('Why is tensor ownership important on GPUs?')};
  });
  assert.equal(levels.gpu,'Advanced');
  assert.deepEqual(levels.order,[...levels.order].sort((a,b)=>a-b));
  assert.deepEqual(levels.samples,[
   ['Easy / Fundamentals','rgb(134, 239, 172)'],
   ['Medium / Intermediate','rgb(147, 197, 253)'],
   ['Hard / Advanced / Difficult','rgb(253, 186, 116)']
  ]);
  // Exercise the normal navigation controls in a predictable order.
  await page.evaluate(()=>{
   const chosen=['How do shard!','Two tenants run'].map(prefix=>questions.find(q=>q[0].startsWith(prefix)));
   const others=questions.filter(q=>!chosen.includes(q)).sort((a,b)=>Number(explanationDiagrams[a[0]]?.startsWith("| ")??false)-Number(explanationDiagrams[b[0]]?.startsWith("| ")??false));
   questions.splice(0,questions.length,chosen[0],others.shift(),chosen[1],...others);
  });
  assert.equal(await page.evaluate(()=>questions.length),181);
  assert.match(await page.innerText('#welcome'),/181 questions/);
  await page.click('#start');
  for(const prefix of ['How do shard!', 'Two tenants run']){
   assert.ok((await page.textContent('#question')).startsWith(prefix));
   await page.click('#hint-box summary');
   assert.ok(await page.isVisible('#clue'));
   await page.check('#options input[value="0"]');
   await page.click('#check');
   assert.equal(await page.textContent('#feedback'),'Correct!');
   await page.click('#explanation-box summary');
   const figure=page.locator('#placement-tables');
   assert.equal(await figure.locator('table').count(),2);
   assert.ok(await figure.isVisible());
   assert.ok((await figure.innerText()).includes(prefix.startsWith('Two')?'7 → 8':'Backup'));
   assert.ok(await figure.evaluate(el=>el.scrollWidth<=el.clientWidth && new Set([...el.querySelectorAll('td')].map(td=>getComputedStyle(td).backgroundColor)).size>=3));
   await page.click('#next');
   assert.equal(await page.locator('#placement-tables').count(),0);
   await page.click('#back');
   assert.ok(await figure.isVisible());
   await page.click('#next');
   await page.evaluate(()=>{document.querySelector('#options input').click()});
   await page.click('#check');
   await page.click('#next');
  }
  for(const prefix of ['When Atto starts another','In a typical Atto supervision','An actor awaits','An actor declared','One ordinary Atto','You’re contributing','When you run atto build','An actor needs to read','A checkout actor has','If a checkout actor spawns','What are the five correctness','A cart owns','You build the same','A server runs Atto','You call choose','Two helpers each wait','A cart actor saves','Why does the Atto ecosystem','What does ::','How do packages, namespaces']){
   await page.evaluate(prefix=>{
    i=questions.findIndex(q=>q[0].startsWith(prefix));
    if(i<0)throw Error(prefix);
    history.delete(i);
    show();
   },prefix);
   if(['You build the same','A server runs Atto','You call choose'].includes(prefix)){
    assert.match(await page.innerText('#difficulty'),/Intermediate/);
    await page.click('#hint-box summary');
    if(prefix==='You call choose')assert.match(await page.innerText('#hint-code'),/choose\(rebind Person p, Person bob\): int \{\s+set p <- bob;/);
   }
   const colorless=prefix==='Two helpers each wait';
   if(colorless){
    await page.click('#hint-box summary');
    assert.match(await page.innerText('#clue'),/only one worker/);
   }
   const ownership=prefix==='A cart owns';
   if(ownership){
    await page.click('#hint-box summary');
    assert.match(await page.innerText('#clue'),/same items/);
   }
   const colon=prefix==='What does ::';
   if(colon){
    await page.click('#hint-box summary');
    const code=await page.innerText('#hint-code');
    for(const sample of ['Cart::new()', 'Point::make(2, 3)', '-> int ::', 'Point.diagonal(2)', 'shop.pricing.total(cart)', 'shop::pricing::total(cart)'])assert.ok(code.includes(sample));
   }
   const packages=prefix==='How do packages, namespaces';
   if(packages){
    await page.click('#hint-box summary');
    const code=await page.innerText('#hint-code');
    assert.equal(code.split('use namespace billing;').length,3);
    assert.match(code,/define module Taxes/);
   }
   const repos=prefix==='Why does the Atto ecosystem';
   const correctCount=repos?7:colon||ownership||prefix==='An actor declared'?3:['An actor awaits','One ordinary Atto','You build the same','A server runs Atto','You call choose','How do packages, namespaces'].includes(prefix)?4:1;
   const multi=correctCount>1;
   const legend=page.locator('#options legend');
   assert.equal(await legend.innerText(),multi?'Choose your answer Select all that apply.':'Choose your answer');
   assert.equal(await page.isVisible('#hint'),!multi);
   assert.ok(!(await page.innerText('#question')).includes('Select all that apply.'));
   if(multi)assert.ok(await legend.evaluate(el=>el.offsetHeight<=Math.ceil(parseFloat(getComputedStyle(el).lineHeight))+1 && el.scrollWidth<=el.parentElement.clientWidth));
   assert.equal(await page.locator('#options input[type=checkbox]').count(),repos?10:multi?6:0);
   await page.check('#options input[value="0"]');
   await page.click('#check');
   if(multi){
    assert.ok((await page.textContent('#feedback')).includes('1 of '+correctCount));
    await page.click('#edit');
    for(let n=1;n<correctCount;n++)await page.check('#options input[value="'+n+'"]');
    if(repos){
     await page.check('#options input[value="9"]');
     await page.click('#check');
     assert.match(await page.textContent('#feedback'),/1 incorrect/);
     await page.click('#edit');
     await page.uncheck('#options input[value="9"]');
    }
    await page.click('#check');
   }
   assert.equal(await page.textContent('#feedback'),'Correct!');
   await page.click('#explanation-box summary');
   const spawn=prefix==='If a checkout actor spawns';
   const pillars=prefix.startsWith('What are the five');
   const tree=packages||prefix.startsWith('In a typical');
   if(spawn||pillars)assert.ok((await page.locator('.choice-right').innerText()).includes('see explanation'));
   const diagram=page.locator(spawn?'#spawn-map':pillars?'#pillar-map':tree?'#supervision-tree':'#placement-tables');
   assert.ok(await diagram.isVisible());
   assert.ok(await diagram.evaluate(el=>el.scrollWidth<=el.clientWidth));
   if(colorless){
    assert.deepEqual(await diagram.locator('tr td:last-child').allTextContents(),['Can run','Must wait']);
    assert.deepEqual(await page.locator('#explanation code').allTextContents(),['async fn','std::thread::sleep','tokio::time::sleep','suspends fnc']);
   }
   if(prefix==='A server runs Atto'){
    assert.match(await page.innerText('#explanation'),/serializes the outgoing message.*deserializes/);
    assert.deepEqual(await diagram.locator('tr td:first-of-type').allTextContents(),['Socket I/O','Mailbox I/O','A pauses, B runs']);
   }
   if(prefix==='An actor declared')assert.ok((await diagram.innerText()).includes('Queued'));
   if(prefix==='One ordinary Atto')assert.deepEqual(await diagram.locator('tr td:first-of-type').allTextContents(),['VM-wide','Private','Tenant pool']);
   const branding=prefix==='You’re contributing';
   const build=prefix==='When you run atto build', grant=prefix==='An actor needs to read';
   if(build)assert.deepEqual(await page.locator('#question code').allTextContents(),['atto build','attoc']);
   if(grant)assert.deepEqual(await diagram.locator('th[scope=row]').allTextContents(),['Trusted host','Supervisor','Child actor']);
   const cart=prefix==='A checkout actor has';
   if(cart){
    assert.equal(await page.locator('#question code').textContent(),'ActorRef');
    assert.deepEqual(await diagram.locator('tr:last-child td').allTextContents(),['Receives 3','Sends 3']);
   }
   if(branding){
    assert.deepEqual(await page.locator('#question code').allTextContents(),['ores','oreslang']);
    assert.deepEqual(await diagram.locator('tr td:last-child').allTextContents(),['Use AttoLang','Keep filename','Keep name']);
   }
   if(ownership){
    assert.deepEqual(await diagram.locator('tr td:last-child').allTextContents(),['Allowed','Conflict','Conflict','Allowed','Allowed']);
    assert.deepEqual(await page.locator('#explanation code').allTextContents(),['copy!','copy!!','&T','&mut T','inout']);
    assert.equal(await diagram.locator('.conflict').count(),2);
   }
   if(spawn){
    assert.deepEqual(await diagram.locator('.actor-pair strong').allTextContents(),['Checkout','Payment']);
    assert.deepEqual(await diagram.locator('.flow-line strong').allTextContents(),['Checkout → Orders','Runtime → Orders']);
   }else if(pillars){
    assert.deepEqual(await diagram.locator('li strong').allTextContents(),['Representation','Construction','Transition','Capability','Verification']);
    assert.equal(await diagram.locator('li').evaluateAll(items=>new Set(items.map(el=>getComputedStyle(el).borderLeftColor)).size),5);
   }else if(packages){
    assert.equal(await diagram.getAttribute('aria-label'),'Shop package structure');
    assert.deepEqual(await diagram.locator('ul ul ul span').allTextContents(),['Invoices module','Taxes module']);
    assert.equal(await diagram.locator('ul > li:last-child > ul > li > span').last().textContent(),'notes.atto');
   }else if(tree){
    assert.deepEqual(await diagram.locator('ul ul ul span').allTextContents(),['Cart actor','Checkout actor']);
   }else assert.equal(await diagram.locator('table').count(),prefix==='A cart actor saves'||multi||colorless||branding||build||grant||cart?1:2);
   if(await page.isEnabled('#back')){
    await page.click('#back');
    if(tree||spawn||pillars)assert.ok(!(await diagram.isVisible()));
    await page.evaluate(()=>{i++;show()});
    assert.ok(await diagram.isVisible());
   }
  }
  for(const [prefix,level,count] of [
   ['What does the draft native-header','Advanced',1],['Acme and Globex','Intermediate',4],
   ['You start an Atto worker','Intermediate',4],['A host cannot enforce','Advanced',1],
   ['One server hosts',null,1],['You change how',null,4],['An Atto library exports','Advanced',1],
   ['Suppose OresVM workers',null,4],['In Cart::new','Intermediate',1],['A function finishes using','Easy',1]
  ]){
   await page.evaluate(prefix=>{
    i=questions.findIndex(q=>q[0].startsWith(prefix));
    if(i<0)throw Error(prefix);
    history.delete(i);
    show();
   },prefix);
   if(level)assert.ok((await page.innerText('#difficulty')).includes(level));
   await page.click('#hint-box summary');
   assert.ok(await page.isVisible('#clue'));
   if(prefix==='You start an Atto worker'){
    const code=await page.innerText('#hint-code');
    assert.match(code,/schedule.*max_parallelism = 2;.*resources.*mailbox_capacity = 100;.*init.*seed = 42;/s);
   }
   if(prefix==='In Cart::new')assert.match(await page.innerText('#hint-code'),/Point::make/);
   for(let n=0;n<count;n++)await page.check('#options input[value="'+n+'"]');
   await page.click('#check');
   assert.equal(await page.textContent('#feedback'),'Correct!');
   await page.click('#explanation-box summary');
   const tenant=prefix==='Acme and Globex';
   const diagram=page.locator(tenant?'#supervision-tree':prefix.startsWith('What does the draft')?'#text-diagram':'#placement-tables');
   assert.ok(await diagram.isVisible());
   if(tenant)assert.deepEqual(await diagram.locator(':scope > li > ul > li > span').allTextContents(),['Shared by both tenants','Acme TenantVM · generation 7','Globex TenantVM · generation 4']);
   if(!prefix.startsWith('What does the draft'))assert.ok(await diagram.evaluate(el=>el.scrollWidth<=el.clientWidth));
  }
  for(const [prefix,id,example] of [
   ['How can Atto prevent invalid state','#state-map','PaidOrder'],
   ['An Atto photo app needs','#infra-map','durable queue'],
   ['An Atto ML job needs','#memory-map','4 GiB'],
   ['Can OresVM load a new actor','#loading-map','compiled handler'],
   ['Your compiled Atto app is the guest','#guest-host-map','Host mailbox I/O'],
   ['Which Atto compilers could power','#native-app-map','GraalVM Native Image'],
   ['Is a separate actor heap by itself','#tenant-security-diagram',null]
  ]){
   await page.evaluate(prefix=>{
    i=questions.findIndex(q=>q[0].startsWith(prefix));
    if(i<0)throw Error(prefix);
    history.delete(i);
    show();
   },prefix);
   await page.click('#hint-box summary');
   assert.ok(await page.isVisible('#clue'));
   const nativeApp=id==='#native-app-map';
   if(nativeApp){
    assert.match(await page.innerText('#difficulty'),/Intermediate/);
    assert.equal(await page.locator('#options input[type=checkbox]').count(),6);
   }
   for(let n=0;n<(nativeApp?4:1);n++)await page.check('#options input[value="'+n+'"]');
   await page.click('#check');
   assert.equal(await page.textContent('#feedback'),'Correct!');
   await page.click('#explanation-box summary');
   const diagram=page.locator(id);
   assert.ok(await diagram.isVisible());
   assert.equal(await page.locator('figure[data-question]:visible').count(),1);
   if(id==='#guest-host-map'){
    assert.equal(await diagram.locator('.flow-line').count(),3);
    assert.match(await page.innerText('#question'),/OresVM.*host/);
    assert.match(await page.innerText('#hint-box'),/payment reply/);
   }
   if(example)assert.ok((await diagram.innerText()).includes(example));
   assert.ok(await diagram.evaluate(el=>el.scrollWidth<=el.clientWidth));
  }
  assert.deepEqual(errors,[]);
  await page.close();
 }
} finally {await browser.close()}
