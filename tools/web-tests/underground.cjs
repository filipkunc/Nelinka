const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const key = 'nelinka-workshop-level-v2';
(async () => {
  const browser = await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
  try {
    const page = await browser.newPage({viewport:{width:1440,height:944}});
    const errors=[];
    page.on('pageerror', e=>errors.push(e.message));
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
    const settle=async()=>{
      const frame=await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(before=>Number(document.querySelector('canvas').dataset.frame)>=Number(before)+2,frame);
    };
    const press=async chord=>{
      const keys=chord.split('+');
      for(const k of keys) await page.keyboard.down(k);
      await settle();
      for(const k of keys.reverse()) await page.keyboard.up(k);
      await settle();
    };
    const click=async(x,y)=>{await page.mouse.click(x,y+44);await settle();};
    const save=async()=>{await press('Control+s');return page.evaluate(k=>JSON.parse(localStorage.getItem(k)),key);};
    const ui=require('./editor-ui.cjs')(page,click,press,settle);
    await page.locator('canvas').focus();
    const original=await save();
    await click(348,15);await click(400,74);
    const burrow=await save();
    assert.equal(burrow.name,'Burrow adventure');
    assert.equal(burrow.version,7);
    await press('Control+z');assert.deepEqual(await save(),original);
    await press('Control+Shift+z');assert.deepEqual(await save(),burrow);
    for(const [name,field,kind] of [['Rock','surfaces','rock'],['Cave backdrop','objects','cave_backdrop']]) {
      await ui.choose(name);
      await page.mouse.move(700,300);await page.mouse.down();await settle();
      await page.mouse.move(900,420,{steps:8});await settle();await page.mouse.up();await settle();
      const placed=await save();
      assert.equal(placed[field].length,burrow[field].length+1);
      assert.equal(placed[field].at(-1)[field==='surfaces'?'material':'kind'],kind);
      await press('Control+z');assert.deepEqual(await save(),burrow);
    }
    await ui.choose('Mine lamp');
    await click(800,300);
    const lit=await save();
    assert.equal(lit.objects.length,burrow.objects.length+1);
    assert.equal(lit.objects.at(-1).kind,'mine_lamp');
    await press('Control+z');assert.deepEqual(await save(),burrow);
    await ui.clearSearch();
    // Inspect the actual underground scene, keeping the authored fixture intact.
    fs.mkdirSync(path.resolve(__dirname,'../../screenshots'),{recursive:true});
    for (const [name,spawn] of [['entrance',[820,632]],['interior',[1550,720]],['exit',[2480,570]]]) {
      await page.evaluate(({key,level,spawn})=>localStorage.setItem(key,JSON.stringify({...level,spawn})),{key,level:burrow,spawn});
      await ui.load();await press('Tab');
      for(let i=0;i<10;i++) await settle();
      await page.screenshot({path:path.resolve(__dirname,`../../screenshots/underground-${name}.png`)});
      await press('Tab');
    }
    const stopped=await save();
    assert.deepEqual(stopped.surfaces,burrow.surfaces);
    assert.deepEqual(stopped.objects,burrow.objects);
    assert.deepEqual(errors,[]);
    console.log('Underground: menu, migration, palette drags, undo/redo and play passed');
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exit(1);});
