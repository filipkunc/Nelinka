const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const key='nelinka-workshop-level-v2';
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text()))errors.push(m.text());});
  await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const frame=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,frame);};
  const click=async(x,y)=>{await page.mouse.click(x,y+78);await settle();};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  const drag=async(a,b)=>{await page.mouse.move(a[0],a[1]+78);await page.mouse.down();await settle();await page.mouse.move(b[0],b[1]+78,{steps:12});await settle();await page.mouse.up();await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(k=>JSON.parse(localStorage.getItem(k)),key);};
  const ui=require('./editor-ui.cjs')(page,click,press,settle);
  const base=await save();
  // The inspector starts hidden, including on the first placement.
  await ui.search('Bee');await drag([110,250],[800,250]);
  assert.deepEqual((await save()).objects.at(-1).position,[224,208]);
  await press('Control+z');assert.deepEqual(await save(),base);
  await ui.clearSearch();await click(1395,62); // Open the inspector for property checks.
  // Typing all editor hotkeys, Delete, and Tab in search must not change the level or enter play.
  await click(80,128);await page.keyboard.type('bpecvng');await press('Backspace');await press('Tab');await press('Escape');
  await ui.clearSearch();assert.deepEqual(await save(),base);
  await ui.search('Hedgehog');
  await drag([110,250],[800,250]);
  const placed=await save();assert.equal(placed.objects.length,base.objects.length+1);assert.equal(placed.objects.at(-1).kind,'hedgehog');
  assert.deepEqual(placed.objects.at(-1).position,[304,208]);
  await press('Control+z');assert.deepEqual(await save(),base);await press('Control+Shift+z');assert.deepEqual(await save(),placed);
  // Inspector dragging is one document transaction, even across many frames.
  await click(800,250);await drag([1345,190],[1385,190]);
  const tuned=await save();assert.ok(tuned.objects.at(-1).travel[0]>placed.objects.at(-1).travel[0]);
  await press('Control+z');assert.deepEqual(await save(),placed);
  await press('Control+z');assert.deepEqual(await save(),base);
  // Dropping outside the canvas and cancelling a drag leave history alone.
  await drag([110,250],[90,550]);assert.deepEqual(await save(),base);
  await page.mouse.move(110,328);await page.mouse.down();await settle();await page.mouse.move(800,328,{steps:10});await settle();await press('Escape');await page.mouse.up();await settle();assert.deepEqual(await save(),base);
  // Scroll the object library; canvas zoom and world coordinates stay unchanged.
  await ui.clearSearch();await page.mouse.move(110,500);await page.waitForTimeout(500);
  const paletteClip={x:10,y:344,width:180,height:280};
  const beforeWheel=await page.screenshot({clip:paletteClip});
  await page.mouse.wheel(0,120);await page.waitForTimeout(500);
  assert.notDeepEqual(await page.screenshot({clip:paletteClip}),beforeWheel,'one wheel event must visibly scroll the palette');
  await ui.search('Duckling');await drag([110,250],[800,250]);
  const duck=await save();assert.deepEqual(duck.objects.at(-1).position,[304,208]);
  await press('Control+z');assert.deepEqual(await save(),base);
  // Hidden inspector expands the canvas; hit testing follows its actual rectangle.
  await click(1395,62);await ui.search('Bee');await drag([110,250],[1000,250]);
  const wide=await save();assert.deepEqual(wide.objects.at(-1).position,[368,208]);
  await press('Control+z');assert.deepEqual(await save(),base);await click(1395,62);
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await ui.clearSearch();await click(100,162);await click(80,251); // Creatures category.
  await page.screenshot({path:path.join(shots,'visual-palette.png')});
  // Resize and repeat placement to verify viewport hit testing uses current layout.
  await page.setViewportSize({width:1000,height:778});await settle();await page.waitForTimeout(300);
  await ui.search('Bee');await drag([110,250],[600,250]);
  const small=await save();assert.equal(small.objects.at(-1).kind,'bee');assert.deepEqual(small.objects.at(-1).position,[320,272]);
  await page.screenshot({path:path.join(shots,'editor-compact.png')});
  await press('Control+z');assert.deepEqual(await save(),base);
  assert.deepEqual(errors,[]);
  console.log('PASS: search focus, palette drop/undo/redo/cancel, numeric drag transaction, independent scrolling, hidden inspector, resize and real artwork');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
