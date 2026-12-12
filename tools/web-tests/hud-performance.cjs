const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
(async()=>{
 const browser=await chromium.launch({args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:360,height:800},isMobile:true,hasTouch:true});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.goto(process.env.NELINKA_CAMPAIGN_URL || 'http://127.0.0.1:8765/player.html');
  await page.locator('#loading').waitFor({state:'hidden',timeout:60000});
  assert.equal(await page.locator('#performance').isVisible(),false);
  await page.locator('[data-level="4"]').click();
  await page.locator('#hud').waitFor();
  for(const width of [360,384,412]) {
   await page.setViewportSize({width,height:800});
   assert.equal(await page.locator('#sound-icon').isVisible(),true);
   assert.equal(await page.locator('#pause [aria-hidden]').isVisible(),true);
   const hud=await page.locator('#hud').boundingBox();
   assert.ok(hud.height<=52,'portrait HUD should occupy a single compact row');
   for(const id of ['sound','pause']) {
    const b=await page.locator('#'+id).boundingBox();
    assert.ok(b.width>=44 && b.height>=44 && b.x+b.width<=width);
   }
  }
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.screenshot({path:path.join(shots,'compact-portrait-hud.png')});
  await page.locator('#pause').click();
  await page.locator('#performance').waitFor();
  const bones=page.locator('#bones');
  assert.equal(await bones.getAttribute('aria-pressed'),'false');
  await bones.click();
  await page.waitForFunction(()=>document.getElementById('bones').getAttribute('aria-pressed')==='true');
  assert.equal(await page.locator('#overlay').isVisible(),true);
  assert.equal(await page.locator('#hud').isVisible(),false);
  assert.equal(await page.locator('#performance').getAttribute('aria-pressed'),'false');
  await page.locator('#performance').click();
  await page.waitForFunction(()=>document.getElementById('performance').getAttribute('aria-pressed')==='true');
  assert.equal(await page.locator('#overlay').isVisible(),true,'diagnostics must not resume gameplay');
  await page.locator('#continue').click();
  await page.locator('#overlay').waitFor({state:'hidden'});
  await page.waitForTimeout(200);
  await page.screenshot({path:path.join(shots,'portrait-performance.png')});
  await page.keyboard.press('F8');
  await page.waitForFunction(()=>document.getElementById('bones').getAttribute('aria-pressed')==='false');
  assert.equal(await page.locator('#performance').getAttribute('aria-pressed'),'true');
  await page.keyboard.press('F10');
  await page.waitForFunction(()=>document.getElementById('performance').getAttribute('aria-pressed')==='false');
  await page.locator('#pause').click();
  assert.equal(await page.locator('#performance').getAttribute('aria-pressed'),'false','F10 and menu share one state');
  await page.locator('#performance').click();
  await page.waitForFunction(()=>document.getElementById('performance').getAttribute('aria-pressed')==='true');
  await page.locator('#performance').click();
  await page.waitForFunction(()=>document.getElementById('performance').getAttribute('aria-pressed')==='false');
  await page.locator('#continue').click();
  await page.locator('#sound').click();
  assert.equal(await page.locator('#sound').getAttribute('aria-pressed'),'true');
  assert.equal(await page.locator('#sound').getAttribute('aria-label'),'Zapnout zvuk');
  assert.deepEqual(errors,[]);
  console.log('PASS: compact portrait HUD, accessible controls, pause-menu diagnostics, F8 and F10 synchronization and resume');
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
