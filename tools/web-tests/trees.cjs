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
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,f);};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  const canvasTop=(await page.locator('canvas').boundingBox()).y;
  const click=async(x,y)=>{await page.mouse.click(x,y+canvasTop);await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(k=>JSON.parse(localStorage.getItem(k)),key);};
  // The scene center is (832, 476) inside the canvas; HTML controls sit above it.
  const screen=p=>[(p[0]-250)*1.4+832,(p[1]-368)*1.4+476+canvasTop];
  const drag=async(a,b)=>{await page.mouse.move(...a);await page.mouse.down();await settle();await page.mouse.move(...b,{steps:12});await settle();await page.mouse.up();await settle();};
  const ui=require('./editor-ui.cjs')(page,click,press,settle);
  const base=await save();
  await ui.choose('Tree trunk');
  await drag(screen([192,128]),screen([256,448]));
  const planted=await save();
  const trunk=planted.surfaces.at(-1);
  assert.deepEqual(trunk.a,[192,128]);assert.deepEqual(trunk.b,[256,128]);assert.equal(trunk.depth,320);assert.equal(trunk.one_way,true);
  await press('p');await drag(screen([195,306]),screen([32,240]));
  const left=await save();assert.equal(left.surfaces.at(-1).b[0],192);assert.ok(Math.abs(left.surfaces.at(-1).b[1]-306)<0.8);
  await press('p');await drag(screen([260,222]),screen([432,144]));
  const right=await save();assert.equal(right.surfaces.at(-1).a[0],256);assert.ok(Math.abs(right.surfaces.at(-1).a[1]-222)<0.8);
  await press('Control+z');assert.deepEqual(await save(),left);
  await press('Control+z');assert.deepEqual(await save(),planted);
  await press('Control+z');assert.deepEqual(await save(),base);
  // Searching Tree also shows Tree trunk: select the second result.
  await ui.search('Tree');await click(110,326);
  await page.mouse.move(...screen([256,448]));await settle();
  assert.deepEqual(await save(),base,'hover preview must not enter the document');
  await page.mouse.click(...screen([256,448]));await settle();
  const tree=await save();assert.equal(tree.surfaces.length,base.surfaces.length+5);
  const added=tree.surfaces.slice(base.surfaces.length);
  assert.deepEqual(added[0].a,[224,96]);assert.deepEqual(added[0].b,[288,96]);assert.equal(added[0].depth,352);
  assert.equal(new Set(tree.surfaces.map(s=>s.id).concat(tree.treats.map(t=>t.id),tree.objects.map(o=>o.id))).size,tree.surfaces.length+tree.treats.length+tree.objects.length);
  await press('Tab');await settle();await press('Tab');assert.deepEqual(await save(),tree);
  await press('Control+z');assert.deepEqual(await save(),base);
  await press('Control+Shift+z');assert.deepEqual(await save(),tree);
  await press('Control+z');
  // Dragging out of the palette uses the same five-piece preset and one undo.
  await ui.search('Tree');await drag([110,canvasTop+326],screen([256,448]));
  assert.deepEqual(await save(),tree);
  await press('Control+z');assert.deepEqual(await save(),base);
  await page.mouse.move(110,canvasTop+326);await page.mouse.down();await settle();
  await page.mouse.move(...screen([256,448]),{steps:12});await settle();await press('Escape');await page.mouse.up();await settle();
  assert.deepEqual(await save(),base,'cancelled tree palette preview must leave no pieces');
  await press('Control+Shift+z');assert.deepEqual(await save(),tree);
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});await settle();
  assert.deepEqual(await save(),tree);
  await page.mouse.move(832,canvasTop+476);await page.mouse.wheel(0,3);await page.waitForTimeout(300);await settle();
  await page.mouse.move(80,60);await settle();
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.screenshot({path:path.join(shots,'tree-editor.png')});
  assert.deepEqual(errors,[]);
  console.log('PASS: upright trunk drawing, both-side attachment, tree placement, stable IDs, preview cancellation, undo/redo, playtest isolation, persistence');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
