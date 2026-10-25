// Optional release-build probe. Measures rendered frame cadence, not GPU time.
const { chromium } = require('@playwright/test');
const fs = require('node:fs');
const path = require('node:path');
(async () => {
  const browser = await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
  try {
    for (const lights of [false, true]) {
      const page = await browser.newPage({viewport:{width:1440,height:944}});
      const errors=[];
      page.on('pageerror', e=>errors.push(e.message));
      const level=JSON.parse(fs.readFileSync(path.join(__dirname,'../../levels/burrow.json')));
      level.spawn=[1550,720];
      if (!lights) level.objects=level.objects.filter(o=>o.kind!=='mine_lamp');
      await page.addInitScript(level=>localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(level)),level);
      await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
      await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
      await page.locator('canvas').focus();
      await page.keyboard.press('Tab');
      const measure=async count=>{
        const start=await page.evaluate(()=>({frame:Number(document.querySelector('canvas').dataset.frame),time:performance.now()}));
        await page.waitForFunction(({start,count})=>Number(document.querySelector('canvas').dataset.frame)>=start.frame+count,{start,count},{timeout:120000});
        return page.evaluate(start=>({frames:Number(document.querySelector('canvas').dataset.frame)-start.frame,ms:performance.now()-start.time}),start);
      };
      await measure(30);
      const result=await measure(120);
      if(errors.length) throw new Error(errors.join('\n'));
      console.log(`${lights?'Lit':'Unlit'} stationary burrow, SwiftShader WebGL: ${(result.ms/result.frames).toFixed(2)} ms/rendered frame (${result.frames} frames)`);
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exit(1);});
