const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text()))errors.push(m.text());});
  const key='nelinka-workshop-level-v2';
  const creature=(id,kind,position)=>({id,kind,position,size:kind==='duckling'?[30,30]:[44,29],travel:[60,0],period:6.5,speed:kind==='frog'?70:32,text:''});
  const fixture={version:10,name:'Creature slope footing',spawn:[40,520],exit:[1800,520],treats:[],objects:[
   creature(10,'frog',[100,316]),creature(11,'hedgehog',[190,280]),creature(12,'duckling',[250,237]),
   creature(13,'frog',[390,256]),creature(14,'hedgehog',[470,288]),creature(15,'duckling',[570,309]),
  ],surfaces:[
   {id:0,a:[-256,520],b:[2048,520],depth:500,material:'grass',one_way:false},
   {id:1,a:[40,340],b:[280,244],depth:24,material:'wood',one_way:true},
   {id:2,a:[360,244],b:[600,340],depth:72,material:'grass',one_way:false},
  ]};
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,f);};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  await page.locator('canvas').focus();await settle();
  await page.mouse.move(832,520);await page.mouse.wheel(0,3);await page.waitForTimeout(200);await settle();await page.mouse.move(80,60);
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.screenshot({path:path.join(shots,'creature-slopes-editor.png')});
  await press('F8');
  await page.screenshot({path:path.join(shots,'creature-bones-editor.png')});
  await press('F8');
  await press('Tab');await page.mouse.move(832,520);await page.mouse.wheel(0,4);await page.waitForTimeout(2000);await settle();await page.mouse.move(80,60);
  await page.screenshot({path:path.join(shots,'creature-slopes-play.png')});
  await press('F8');
  await page.screenshot({path:path.join(shots,'creature-bones-play.png')});
  await press('F8');
  await press('r');await page.waitForTimeout(300);await press('Tab');await press('Control+s');
  assert.deepEqual(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key),fixture);
  // Reproduce a creature authored on a lower floor buried inside a raised bank.
  const overlap={...fixture,name:'Creature overlap footing',spawn:[60,448],objects:[
   creature(11,'hedgehog',[300,448]),creature(12,'duckling',[420,103.5]),
  ],surfaces:[
   {id:0,a:[-256,448],b:[2048,448],depth:500,material:'grass',one_way:false},
   {id:1,a:[160,220],b:[480,100],depth:400,material:'grass',one_way:false},
  ]};
  await page.evaluate(({key,overlap})=>localStorage.setItem(key,JSON.stringify(overlap)),{key,overlap});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});await settle();
  await page.mouse.move(80,60);await page.screenshot({path:path.join(shots,'creature-overlap-editor.png')});
  // Pick the hedgehog on the visible slope, far above its saved anchor.
  await page.mouse.click((300-160)*1.4+832,(155.5-368)*1.4+520);await settle();
  await press('Delete');await press('Control+s');
  const erased=await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key);
  assert.deepEqual(erased.objects.map(o=>o.id),[12]);assert.deepEqual(erased.surfaces,overlap.surfaces);
  await press('Control+z');await press('Control+s');
  assert.deepEqual(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key),overlap);
  await press('Tab');await page.waitForTimeout(1500);await settle();
  await page.screenshot({path:path.join(shots,'creature-overlap-play.png')});
  await press('r');await press('Tab');await press('Control+s');
  assert.deepEqual(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key),overlap);
  assert.deepEqual(errors,[]);
  console.log('PASS: creature slopes/overlaps in editor and play, picking/erase/undo at exposed surface, restart/save isolation, WebGL rendering');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
