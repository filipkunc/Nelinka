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
  page.on('console',m=>{if(m.type()==='error'||/uniform.*(size|not found)|GL_INVALID|PanicHookInfo|CONTEXT_LOST_WEBGL/i.test(m.text()))errors.push(m.text());});
  await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle = async () => {
      const frame = await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(before => Number(document.querySelector('canvas').dataset.frame) >= Number(before) + 2, frame);
    };
  const press = async chord => {
      const keys = chord.split('+');
      for (const key of keys) await page.keyboard.down(key);
      await settle();
      for (const key of keys.reverse()) await page.keyboard.up(key);
      await settle();
    };
  const click=async(x,y)=>{await page.mouse.click(x,y+78);await settle();};
  const drag=async(a,b)=>{await page.mouse.move(a[0],a[1]+78);await page.mouse.down();await settle();await page.mouse.move(b[0],b[1]+78,{steps:12});await settle();await page.mouse.up();await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key);};
  const load=async fixture=>{await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});await page.reload();await page.locator('canvas[data-ready=true]').waitFor();await page.locator('canvas').focus();await settle();await click(1395,62);};
  const screen=p=>[(p[0]-250)*1.4+720,(p[1]-368)*1.4+476];
  const base={version:10,name:'Object refinement review',spawn:[150,448],exit:[1800,448],treats:[],objects:[],surfaces:[{id:0,a:[-256,600],b:[2200,600],depth:650,material:'grass',one_way:false}]};
  const ui = require('./editor-ui.cjs')(page, click, press, settle);
  await load(base);
  await ui.choose('Water');
  await drag(screen([160,208]),screen([352,320]));
  const water=await save();assert.equal(water.objects[0].kind,'water');assert.deepEqual(water.objects[0].size,[192,112]);
  await drag(screen([352,320]),screen([400,352]));
  const resized=await save();assert.deepEqual(resized.objects[0].size,[240,144]);assert.deepEqual(resized.objects[0].position,[280,208]);
  await press('Control+z');assert.deepEqual(await save(),water);
  await press('Control+Shift+z');assert.deepEqual(await save(),resized);
  // Cancel a handle drag without introducing an undo entry.
  await click(...screen([280,250]));
  await page.mouse.move(...((p)=>[p[0],p[1]+78])(screen([400,352])));await page.mouse.down();await settle();
  await page.mouse.move(...((p)=>[p[0],p[1]+78])(screen([432,384])),{steps:6});await settle();
  await press('Escape');await page.mouse.up();await settle();assert.deepEqual(await save(),resized);
  await press('Control+z');assert.deepEqual(await save(),water);await press('Control+z');assert.deepEqual(await save(),base);
  await ui.choose('Leaf lift');await click(...screen([400,400]));
  const leaf=await save();assert.equal(leaf.objects[0].kind,'leaf_lift');
  await drag(screen([400,112]),screen([448,160]));
  const travel=await save();assert.deepEqual(travel.objects[0].travel,[48,-240]);assert.deepEqual(travel.objects[0].position,[400,400]);
  await press('Control+z');assert.deepEqual(await save(),leaf);
  const tour=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../../levels/objects-tour.json'),'utf8'));
  const obj=(kind,id,position,size)=>({...structuredClone(tour.objects.find(o=>o.kind===kind)),id,position,size,travel:[0,0]});
  const fixture={...base,objects:[obj('moving_log',1,[150,448],[180,48]),obj('sinking_stone',2,[330,448],[125,24]),obj('duckling',3,[370,420],[30,30]),obj('water',4,[450,540],[500,120]),obj('waterfall',5,[470,200],[96,340])]};
  await load(fixture);await page.waitForTimeout(900);
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.screenshot({path:path.join(shots,'refinements-editor.png')});
  const clip={x:990,y:350,width:80,height:250};
  const first=await page.screenshot({clip});await page.waitForTimeout(500);
  assert.notDeepEqual(await page.screenshot({clip}),first,'waterfall must stream with a stationary camera');
  await press('Tab');await page.waitForTimeout(500);
  await page.screenshot({path:path.join(shots,'refinements-log.png')});
  await page.keyboard.down('e');await page.waitForTimeout(60);
  await page.screenshot({path:path.join(shots,'refinements-bark.png')});await page.keyboard.up('e');
  await press('Tab');assert.deepEqual(await save(),fixture);
  // Start directly on the sinking stone and inspect its warning before descent.
  const stoneFixture={...fixture,spawn:[330,448]};
  await load(stoneFixture);await page.waitForTimeout(1200);await settle();await press('Tab');await page.waitForTimeout(100);
  await page.screenshot({path:path.join(shots,'refinements-stone-warning-a.png')});
  await page.waitForTimeout(160);
  await page.screenshot({path:path.join(shots,'refinements-stone-warning-b.png')});
  await press('Tab');assert.deepEqual(await save(),stoneFixture);
  assert.deepEqual(errors,[]);
  console.log('PASS: water rectangle creation, corner resize, undo/redo/cancel, leaf travel handle, flowing waterfall, log/bark visual review and snapshot isolation');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
