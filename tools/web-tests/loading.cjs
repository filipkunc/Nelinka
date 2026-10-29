const {chromium} = require('@playwright/test');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const base = process.env.NELINKA_CAMPAIGN_URL || 'http://127.0.0.1:8765/player.html';
(async () => {
  const browser = await chromium.launch({headless:true, args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
  try {
    const page = await browser.newPage({viewport:{width:412,height:892},isMobile:true,hasTouch:true});
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    let release;
    const gate = new Promise(resolve => release = resolve);
    await page.route('**/*.wasm.gz*', async route => { await gate; await route.continue(); });
    await page.goto(base, {waitUntil:'domcontentloaded'});
    assert.equal(await page.locator('#loading').isVisible(), true);
    assert.equal(await page.locator('#continue').isVisible(), false);
    const shots = path.resolve(__dirname, '../../screenshots');
    fs.mkdirSync(shots, {recursive:true});
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    await page.screenshot({path:path.join(shots,'mobile-loading.png')});
    await page.evaluate(() => {
      window.downloadSamples = [];
      const progress = document.getElementById('loading-progress');
      new MutationObserver(() => {
        if (progress.hasAttribute('value')) window.downloadSamples.push([progress.value,progress.max]);
      }).observe(progress,{attributes:true});
    });
    release();
    await page.locator('#loading').waitFor({state:'hidden',timeout:60000});
    assert.equal(await page.evaluate(() => window.downloadSamples.some(([value,max]) => value > 0 && value < max)),true,'show real progress before the download completes');
    await page.locator('[data-level="0"]').click();
    await page.locator('#touch').waitFor();
    for (const width of [360,384,412]) {
      await page.setViewportSize({width,height:892});
      const boxes = await page.locator('#touch button').evaluateAll(buttons => buttons.map(button => {
        const r = button.getBoundingClientRect(); return {left:r.left,right:r.right,width:r.width,height:r.height};
      }));
      assert.equal(boxes.length,5);
      boxes.forEach((r,i) => {
        assert.ok(r.left >= 0 && r.right <= width && r.width >= 44 && r.height >= 44);
        if (i) assert.ok(r.left >= boxes[i-1].right, 'touch controls must not overlap');
      });
      const heights = await page.locator('#hud button').evaluateAll(buttons => buttons.map(b => b.getBoundingClientRect().height));
      assert.equal(heights[0], heights[1]);
    }
    const client = await page.context().newCDPSession(page);
    const right = await page.locator('[data-bit="2"]').boundingBox();
    const jump = await page.locator('[data-bit="4"]').boundingBox();
    await client.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[right,jump].map((r,i)=>({x:r.x+r.width/2,y:r.y+r.height/2,id:i+1}))});
    assert.equal(await page.evaluate(()=>window.nelinkaCampaign.bits),6);
    assert.equal(await page.locator('#touch .held').count(),2);
    await client.send('Input.dispatchTouchEvent',{type:'touchCancel',touchPoints:[]});
    assert.equal(await page.evaluate(()=>window.nelinkaCampaign.bits),0);
    assert.equal(await page.locator('#touch .held').count(),0);
    await page.screenshot({path:path.join(shots,'mobile-portrait-controls.png')});
    assert.deepEqual(errors,[]);
    await page.close();

    const failure = await browser.newPage();
    await failure.route('**/*.wasm*', route => route.fulfill({status:503,body:'Unavailable'}));
    await failure.goto(base);
    await failure.locator('#loading-retry').waitFor();
    assert.match(await failure.locator('#loading-label').textContent(),/nezdařilo/);
    assert.equal(await failure.locator('#loading-progress').isVisible(),false);
    // A retry really reloads, and older browsers can still use uncompressed WASM.
    await failure.unroute('**/*.wasm*');
    await failure.addInitScript(() => { window.DecompressionStream = undefined; });
    await failure.locator('#loading-retry').click();
    await failure.locator('canvas[data-ready=true]').waitFor({timeout:60000});
    await failure.locator('#loading').waitFor({state:'hidden'});
    await failure.close();
    console.log('PASS: delayed loading, compressed startup, failed download/retry, raw fallback, portrait touch sizing and simultaneous input');
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode=1; });
