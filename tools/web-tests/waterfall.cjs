// Real shader/input checks with a controlled clock, plus review frames of the
// dog entering, standing in, jumping through, and leaving the falling sheet.
const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const key='nelinka-workshop-level-v2';
(async()=>{
 const webgpu=process.argv.includes('--webgpu');
 const dpr=Number(process.env.NELINKA_DPR||1);
 const args=webgpu
  ? ['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=vulkan','--use-vulkan=swiftshader','--enable-features=Vulkan','--disable-vulkan-surface']
  : ['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader'];
 args.push(`--force-device-scale-factor=${dpr}`);
 const browser=await chromium.launch({headless:true,args});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978},deviceScaleFactor:dpr});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if((m.type()==='error'||/invalid.*(shader|pipeline|command)|error while parsing wgsl/i.test(m.text()))&&!errors.includes(m.text())&&errors.length<16)errors.push(m.text());});
  const object=(id,kind,position,size)=>({id,kind,position,size,travel:[0,0],period:6.5,speed:0,text:''});
  const fixture={version:10,name:'Waterfall interaction',spawn:[280,500],exit:[1800,500],treats:[],
   surfaces:[{id:0,a:[-300,500],b:[2000,500],depth:400,material:'grass',one_way:false}],
   objects:[object(1,'waterfall',[440,210],[140,290]),object(2,'water',[440,510],[420,130])]};
  await page.addInitScript(({key,fixture})=>{
   localStorage.setItem(key,JSON.stringify(fixture));
   window.waterfallTime=10000;
   performance.now=()=>window.waterfallTime;
   window.waterfallWebGPU=false;
   if(typeof GPUAdapter!=='undefined') {
    const request=GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice=async function(...args){const device=await request.apply(this,args);window.waterfallWebGPU=true;return device;};
   }
  },{key,fixture});
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
  if(webgpu) assert.equal(await page.evaluate(()=>window.waterfallWebGPU),true);
  const settle=async()=>{const frame=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+3,frame);};
  const advance=async steps=>{for(let i=0;i<steps;i++){await page.evaluate(()=>window.waterfallTime+=50);await settle();}};
  const press=async chord=>{const keys=chord.split('+');for(const key of keys)await page.keyboard.down(key);await advance(1);for(const key of keys.reverse())await page.keyboard.up(key);await settle();};
  const dir=path.join(__dirname,'../../screenshots/waterfall');fs.mkdirSync(dir,{recursive:true});
  const shot=async name=>page.screenshot({path:path.join(dir,`${name}-${webgpu?'webgpu':'webgl'}-${dpr}.png`)});
  await settle();
  await shot('editor');
  // The upper sheet lies against plain sky, excluding animated foliage and UI.
  const clip={x:884,y:280,width:64,height:120};
  const before=await page.screenshot({clip});
  await advance(8);
  await shot('flow');
  assert.notDeepEqual(await page.screenshot({clip}),before,'Waterfall flows with a stationary camera');
  await page.locator('canvas').focus();await press('Tab');
  await page.keyboard.down('d');await advance(7);await shot('enter');
  await advance(4);await page.keyboard.up('d');await advance(4);await shot('shower');
  await press('Space');await advance(3);await shot('jump');
  await advance(18);await shot('land');
  await page.keyboard.down('d');await advance(14);await page.keyboard.up('d');await advance(16);await shot('leave');
  await press('r');await shot('restart');
  await press('Tab');await press('Control+s');
  // Play, spray, jumping and restart leave the authored level intact.
  assert.deepEqual(await page.evaluate(key=>JSON.parse(localStorage.getItem(key)),key),fixture);
  await page.setViewportSize({width:1100,height:780});await settle();
  await page.mouse.move(780,450);await page.mouse.wheel(0,-100);await advance(2);await shot('resize');
  assert.equal(await page.locator('canvas').evaluate(c=>c.width),1100*dpr);
  assert.deepEqual(errors,[]);
  console.log(`PASS: ${webgpu?'WebGPU':'WebGL2'} waterfall flow, crossing/jump/spray review, restart, authored snapshot, resize and ${dpr}x DPI`);
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
