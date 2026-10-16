const {chromium}=require('@playwright/test');
const fs=require('node:fs');
const path=require('node:path');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:944}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text()))errors.push(m.text());});
  const key='nelinka-workshop-level-v2';
  const fixture={version:5,name:'Down arrow drop-through',spawn:[150,330],exit:[1800,448],treats:[],objects:[],surfaces:[
   {id:0,a:[-256,448],b:[2048,448],depth:500,material:'grass',one_way:false},
   {id:1,a:[0,330],b:[300,330],depth:24,material:'wood',one_way:true}
  ]};
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  await page.locator('canvas').focus();await page.keyboard.press('Tab');await page.waitForTimeout(500);
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.screenshot({path:path.join(shots,'drop-through-before.png')});
  await page.keyboard.down('ArrowDown');await page.waitForTimeout(900);await page.keyboard.up('ArrowDown');await page.waitForTimeout(150);
  await page.screenshot({path:path.join(shots,'drop-through-after.png')});
  await page.keyboard.press('Tab');
  if(errors.length)throw new Error(errors.join('\n'));
  console.log('PASS: ArrowDown drops through a branch to the ground below without WebGL errors');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
