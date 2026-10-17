// Real input review: run into a pit, release movement, fall, respawn, restart.
const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const key = 'nelinka-workshop-level-v2';
(async () => {
  const shots = path.resolve(__dirname, '../../screenshots');
  fs.mkdirSync(shots, {recursive:true});
  const browser = await chromium.launch({headless:true, args:[
    '--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'
  ]});
  try {
    const context = await browser.newContext({viewport:{width:1440,height:944},
      recordVideo:{dir:shots,size:{width:1440,height:944}}});
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (m.type()==='error' || /PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text())) errors.push(m.text());
    });
    const level = JSON.parse(fs.readFileSync(path.resolve(__dirname,'../../old_levels/meadow.json'),'utf8'));
    level.spawn = [710,448];
    await page.addInitScript(({key,level}) => localStorage.setItem(key,JSON.stringify(level)),{key,level});
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
    await page.locator('canvas').focus();
    const press = k => page.keyboard.press(k,{delay:60});
    await press('Tab'); await page.waitForTimeout(300);
    await page.keyboard.down('d'); await page.waitForTimeout(450); await page.keyboard.up('d');
    await page.waitForTimeout(200);
    await page.screenshot({path:path.join(shots,'fall-release.png')});
    await page.waitForTimeout(750);
    await page.screenshot({path:path.join(shots,'fall-pit.png')});
    await page.waitForTimeout(2300);
    await page.screenshot({path:path.join(shots,'fall-respawn.png')});
    // Restart halfway down the pit must reset the camera as well.
    await page.keyboard.down('d'); await page.waitForTimeout(450); await page.keyboard.up('d');
    await page.waitForTimeout(900); await press('r'); await page.waitForTimeout(300);
    await page.screenshot({path:path.join(shots,'fall-restart.png')});
    await press('Tab'); await press('Control+s');
    const saved = await page.evaluate(key => JSON.parse(localStorage.getItem(key)),key);
    assert.deepEqual(saved,level,'fall/respawn/restart must preserve the authored level');
    assert.deepEqual(errors,[]);
    const video = page.video();
    await context.close();
    await video.saveAs(path.join(shots,'fall-review.webm'));
    console.log('PASS: pit fall/release/respawn/restart without WebGL errors or document mutation; screenshots/fall-review.webm');
  } finally { await browser.close(); }
})().catch(e => {console.error(e);process.exitCode=1;});
