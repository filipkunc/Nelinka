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
  const object=(id,kind,position,size=[84,60])=>({id,kind,position,size,travel:[0,0],period:6.5,speed:0,text:''});
  const fixture={version:10,name:'Drawing order review',spawn:[150,448],exit:[1800,448],treats:[],objects:[object(2,'sign',[400,400])],surfaces:[
   {id:0,a:[-256,448],b:[2048,448],depth:500,material:'grass',one_way:false},
   {id:1,a:[320,330],b:[560,330],depth:70,material:'wood',one_way:true}
  ]};
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,f);};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  const click=async(x,y)=>{await page.mouse.click(x,y+78);await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key);};
  const load=async level=>{await page.evaluate(({key,level})=>localStorage.setItem(key,JSON.stringify(level)),{key,level});await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});await page.locator('canvas').focus();await settle();};
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await load(fixture);await click(1395,62);
  const world=(x,y)=>[(x-250)*1.4+720,(y-368)*1.4+476];
  await click(...world(340,360));await press('Control+Shift+BracketRight');
  const front=await save();assert.ok(front.layers['1']>0);assert.deepEqual(front.surfaces,fixture.surfaces);
  await page.mouse.move(80,60);await page.screenshot({path:path.join(shots,'layers-front.png')});
  await press('Control+z');assert.deepEqual(await save(),fixture);
  await press('Control+Shift+z');assert.deepEqual(await save(),front);
  await click(...world(600,260));await click(...world(400,370));await press('Delete');
  assert.deepEqual((await save()).surfaces.map(s=>s.id),[0]);
  await press('Control+z');await click(...world(340,360));await press('Control+Shift+BracketLeft');
  const back=await save();assert.ok(back.layers['1']<0);
  await page.mouse.move(80,60);await page.screenshot({path:path.join(shots,'layers-back.png')});
  await click(1270,496);assert.deepEqual(await save(),front);
  await click(1270,530);assert.deepEqual(await save(),back);
  await click(...world(600,260));await click(...world(400,370));await press('Delete');
  assert.equal((await save()).objects.length,0);await press('Control+z');
  await press('Tab');await press('r');await press('Tab');assert.deepEqual(await save(),back);
  await load(back);assert.deepEqual(await save(),back);
  const sleeping={...fixture,name:'Closed-eye sleeping creatures',objects:[object(2,'frog',[225,448],[40,28]),object(3,'bee',[225,380],[36,28]),object(4,'hedgehog',[285,448],[44,29])],surfaces:[fixture.surfaces[0]]};
  await load(sleeping);await press('Tab');
  await page.mouse.move(720,520);await page.mouse.wheel(0,-8);await page.waitForTimeout(250);await settle();
  await page.mouse.move(80,60);await page.screenshot({path:path.join(shots,'creatures-awake.png')});
  await press('e');await page.waitForTimeout(300);await settle();
  await page.screenshot({path:path.join(shots,'creatures-asleep.png')});
  await page.waitForTimeout(3800);await settle();await page.screenshot({path:path.join(shots,'creatures-awake-again.png')});
  await press('Tab');assert.deepEqual(await save(),sleeping);
  assert.deepEqual(errors,[]);
  console.log('PASS: cross-category layer commands, picking, undo/redo, save/reload, play isolation; sleep/wake visual captures');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
