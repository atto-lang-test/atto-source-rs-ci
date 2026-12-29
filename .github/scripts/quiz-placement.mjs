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
  // Exercise the normal navigation controls in a predictable order.
  await page.evaluate(()=>{
   const chosen=['How do shard!','Two tenants run'].map(prefix=>questions.find(q=>q[0].startsWith(prefix)));
   const others=questions.filter(q=>!chosen.includes(q));
   questions.splice(0,questions.length,chosen[0],others.shift(),chosen[1],...others);
  });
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
  assert.deepEqual(errors,[]);
  await page.close();
 }
} finally {await browser.close()}
