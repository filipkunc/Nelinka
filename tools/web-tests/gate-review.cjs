// Visual review of authored gate sizes and the unlocked doorway.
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
  const object=(id,kind,position,size)=>({id,kind,position,size,travel:[0,0],period:6.5,speed:0,text:''});
  const fixture={version:10,name:'Gate artwork review',spawn:[150,448],exit:[1800,448],treats:[],objects:[
   object(1,'gate',[300,268],[42,180]),
   object(2,'gate',[520,268],[96,180]),
   object(3,'gate',[700,348],[80,100]),
   object(4,'key',[190,420],[30,30]),
  ],surfaces:[{id:0,a:[-256,448],b:[2048,448],depth:650,material:'grass',one_way:false}]};
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,f);};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  await page.locator('canvas').focus();await settle();
  await page.mouse.move(832,520);await page.mouse.wheel(0,3);await page.waitForTimeout(200);await settle();
  await page.mouse.move(80,60);
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.screenshot({path:path.join(shots,'gates-closed.png')});
  await press('Tab');await page.keyboard.down('d');await page.waitForTimeout(1000);await page.keyboard.up('d');await settle();
  await page.screenshot({path:path.join(shots,'gate-open.png')});
  await press('Tab');await press('Control+s');
  assert.deepEqual(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key),fixture);
  assert.deepEqual(errors,[]);
  console.log('PASS: gate artwork at three sizes, playtest/save isolation, WebGL rendering; closed/open screenshots captured');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
