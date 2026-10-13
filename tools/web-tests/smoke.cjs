const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const key = 'nelinka-workshop-level-v1';

(async () => {
  const browser = await chromium.launch({ headless: true, args: [
    '--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'
  ] });
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 944 } });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', message => {
      if (message.type() === 'error' || /PanicHookInfo|CONTEXT_LOST_WEBGL/.test(message.text())) errors.push(message.text());
    });
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
    const settle = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    const press = async key => { await page.keyboard.press(key,{delay:60}); await settle(); };
    const click = async (x,y) => { await page.mouse.click(x,y+44); await settle(); };
    const save = async () => {
      await press('Control+s');
      return page.evaluate(key => JSON.parse(localStorage.getItem(key)), key);
    };
    const drag = async (a,b) => {
      await page.mouse.move(a[0],a[1]+44);await page.mouse.down();await settle();
      await page.mouse.move(b[0],b[1]+44,{steps:12});await settle();
      await page.mouse.up();await settle();
    };
    await page.locator('#glcanvas').focus();await settle();
    const original = await save(); assert.equal(original.version,1);

    // Paint a continuous stroke, undo it as one operation, and redo it.
    await press('b'); await drag([500,260],[630,260]);
    const painted=await save();assert.ok(painted.tiles.length>original.tiles.length);
    await press('Control+z');assert.deepEqual(await save(),original);
    await press('Control+Shift+z');assert.deepEqual(await save(),painted);

    // Draw, select and reshape a freeform platform using its endpoint handle.
    await press('p');await drag([760,230],[920,195]);
    let shaped=await save();assert.equal(shaped.platforms.length,original.platforms.length+1);
    const created=shaped.platforms.at(-1);
    const worldToScreen=p=>[(p[0]-900)*0.472+720,(p[1]-300)*0.472+476];
    await press('v');const endpoint=worldToScreen(created.b);
    await drag(endpoint,[endpoint[0],endpoint[1]+30]);
    shaped=await save();assert.notEqual(shaped.platforms.at(-1).b[1],created.b[1]);
    const beforePlay=shaped;
    await press('Tab');await page.keyboard.down('d');await page.keyboard.down('Space');
    await page.waitForTimeout(700);await page.keyboard.up('Space');await page.keyboard.up('d');
    const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
    await page.screenshot({path:path.join(shots,'playtest.png')});
    await press('Tab');assert.deepEqual(await save(),beforePlay);
    // Undo still refers to the endpoint edit from before the playtest.
    await press('Control+z');assert.deepEqual((await save()).platforms.at(-1).b,created.b);
    await press('Control+Shift+z');assert.deepEqual(await save(),beforePlay);
    await page.screenshot({path:path.join(shots,'editor.png')});

    // Reload preserves the saved document; malformed input cannot replace it.
    await page.reload();await page.locator('canvas[data-ready=true]').waitFor();await settle();
    assert.deepEqual(await save(),beforePlay);
    await page.evaluate(key=>localStorage.setItem(key,'{"version":99}'),key);
    await click(150,478); // Load
    assert.deepEqual(await save(),beforePlay);
    assert.deepEqual(errors,[]);
    console.log('PASS: paint, undo/redo, endpoint drag, isolated playtest, persistence, invalid load, WebGL rendering');
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode=1; });
