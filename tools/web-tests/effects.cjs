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
  const tour=JSON.parse(fs.readFileSync(path.resolve(__dirname,'../../levels/objects-tour.json'),'utf8'));
  const water=structuredClone(tour.objects.find(o=>o.kind==='water'));
  water.position=[450,470];water.size=[500,180];
  const fixture={version:10,name:'Water shader review',spawn:[150,448],exit:[1800,448],treats:[],objects:[water],surfaces:[{id:0,a:[-256,448],b:[200,448],depth:650,material:'grass',one_way:false}]};
  await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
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
  await page.locator('canvas').focus();await settle();
  await page.mouse.click(1395,106);await settle(); // Keep the fixture viewport stable.
  await page.waitForTimeout(1000);
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  const clip={x:820,y:740,width:200,height:120};
  const first=await page.screenshot({clip,path:path.join(shots,'water-time-a.png')});
  await page.waitForTimeout(700);await settle();
  const second=await page.screenshot({clip,path:path.join(shots,'water-time-b.png')});
  assert.notDeepEqual(first,second,'water must visibly flow with a stationary editor camera');
  await page.screenshot({path:path.join(shots,'water-shader.png')});
  // A splash/recovery and restart must not change the authored document.
  await press('Tab');await page.keyboard.down('d');await page.waitForTimeout(700);await page.keyboard.up('d');
  await press('r');await press('Tab');await press('Control+s');
  assert.deepEqual(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key),fixture);
  // Resize and zoom exercise framebuffer sampling at different viewport sizes.
  await page.setViewportSize({width:1200,height:844});await settle();
  await page.mouse.move(700,650);await page.mouse.wheel(0,100);await settle();
  await page.screenshot({path:path.join(shots,'water-resized.png')});
  assert.deepEqual(errors,[]);
  console.log('PASS: animated water pixels, shader uniforms, framebuffer resize, zoom, splash/restart and authored snapshot isolation');
 }finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
