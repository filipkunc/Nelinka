const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text()))errors.push(m.text());});
  const key='nelinka-workshop-level-v2';
  const fixture={version:10,name:'Selection commands',spawn:[150,448],exit:[1800,448],treats:[],objects:[],surfaces:[
   {id:0,a:[-256,448],b:[2048,448],depth:500,material:'grass',one_way:false},
   {id:1,a:[320,330],b:[560,330],depth:70,material:'wood',one_way:true}
  ]};
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,f);};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  const click=async(x,y,button='left')=>{await page.mouse.click(x,y+78,{button});await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key);};
  await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});await page.locator('canvas').focus();await settle();
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  const world=(x,y)=>[(x-250)*1.4+832,(y-368)*1.4+476];
  const target=world(340,360);
  await click(...target,'right');await page.mouse.move(80,60);await page.waitForTimeout(250);
  await page.screenshot({path:path.join(shots,'selection-context-menu.png')});
  await press('Escape');assert.deepEqual(await save(),fixture);
  // All four actions are visible and usable while Inspector is closed.
  await click(550,62);const front=await save();assert.ok(front.layers['1']>0);
  await click(650,62);const back=await save();assert.ok(back.layers['1']<0);
  await click(390,62);const copy=await save();assert.equal(copy.surfaces.length,3);
  await click(465,62);assert.deepEqual(await save(),back);
  await press('Control+z');assert.deepEqual(await save(),copy);
  await press('Control+Shift+z');assert.deepEqual(await save(),back);
  const open=async()=>click(...target,'right');
  const command=async offset=>click(target[0]+80,target[1]+offset);
  await open();await command(51);assert.equal((await save()).surfaces.length,3);
  await press('Control+z');assert.deepEqual(await save(),back);
  await open();await command(104);assert.deepEqual(await save(),front);
  await open();await command(130);assert.deepEqual(await save(),back);
  await open();await command(77);const deleted=await save();assert.equal(deleted.surfaces.length,1);
  await open();await command(196);assert.deepEqual(await save(),back); // Undo from empty space.
  await open();await command(222);assert.deepEqual(await save(),deleted);
  await press('Control+z');assert.deepEqual(await save(),back);
  // Clicking outside a menu must not place a shape or erase through it.
  await press('b');await click(700,300,'right');await click(600,350);assert.deepEqual(await save(),back);
  await click(600,350);assert.equal((await save()).surfaces.length,3);
  await press('Control+z');await press('e');await open();await click(650,300);assert.deepEqual(await save(),back);
  await press('v');await open();await command(170); // Properties opens Inspector.
  await page.mouse.move(80,60);await page.waitForTimeout(250);
  await page.screenshot({path:path.join(shots,'selection-properties.png')});
  await click(1395,62); // Close Inspector again.
  await click(700,300);await click(390,62);assert.deepEqual(await save(),back); // Disabled with no selection.
  await page.setViewportSize({width:900,height:744});await settle();
  await page.mouse.move(80,60);await page.screenshot({path:path.join(shots,'selection-toolbar-narrow.png')});
  // Narrow toolbar keeps selection commands in its Edit selection menu.
  await click(410,62);await page.waitForTimeout(250);
  await page.screenshot({path:path.join(shots,'selection-toolbar-menu.png')});
  await press('Escape');assert.deepEqual(await save(),back);
  await click(688,365);await click(410,62);await click(415,172); // Send to back in the compact menu.
  const narrow=await save();assert.deepEqual(narrow.surfaces,back.surfaces);assert.ok(narrow.layers['1']<0);
  await press('b');await click(410,62);await click(550,240);assert.deepEqual(await save(),narrow);
  assert.deepEqual(errors,[]);
  console.log('PASS: toolbar and context actions, targeted selection, undo/redo, non-destructive dismissal, properties, narrow layout');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
