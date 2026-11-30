// Exercise actual WebGPU (the ordinary suite also covers wgpu's WebGL fallback).
const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
(async()=>{
 const browser=await chromium.launch({channel:'chromium',headless:true,args:['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-vulkan=swiftshader','--enable-features=Vulkan,WebGPU','--force-device-scale-factor=2']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978},deviceScaleFactor:2});
  await page.route('**/favicon.ico',route=>route.fulfill({status:204}));
  const errors=[];
  await page.addInitScript(()=>{
    window.webgpuDeviceCreated=false;
    if(typeof GPUAdapter!=='undefined') {
      const request=GPUAdapter.prototype.requestDevice;
      GPUAdapter.prototype.requestDevice=async function(...args){const device=await request.apply(this,args);window.webgpuDeviceCreated=true;return device;};
    }
  });
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
  const tour=JSON.parse(fs.readFileSync(path.join(__dirname,'../../levels/objects-tour.json'),'utf8'));
  const object=(kind,id,position,size)=>({...tour.objects.find(o=>o.kind===kind),id,position,size,travel:[0,0]});
  const fixture={version:10,name:'WebGPU water and DPI',spawn:[150,448],exit:[1800,600],treats:[],surfaces:[{id:0,a:[-256,600],b:[2200,600],depth:300,material:'grass',one_way:false}],objects:[object('water',1,[400,540],[500,120]),object('waterfall',2,[470,200],[96,340]),object('moving_log',3,[300,400],[180,48])]};
  await page.addInitScript(f=>localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(f)),fixture);
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
  assert.equal(await page.evaluate(()=>window.webgpuDeviceCreated),true,'the application must create a real WebGPU device');
  const settle=async()=>{const n=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(n=>+document.querySelector('canvas').dataset.frame>+n+5,n);};
  await settle();
  const first=await page.locator('canvas').screenshot();await settle();
  await page.screenshot({path:path.join(__dirname,'../../screenshots/wgpu-diagnostic.png')});
  assert.deepEqual(errors,[]);
  assert.notDeepEqual(await page.locator('canvas').screenshot(),first,'water and foliage animate through WebGPU');
  await page.setViewportSize({width:1100,height:780});await settle();
  assert.equal(await page.evaluate(()=>document.querySelector('canvas').width),2200,'scene and UI follow device pixel density');
  await page.locator('canvas').focus();
  await page.keyboard.press('Tab');await settle();
  await page.keyboard.press('Tab');await settle();
  await page.keyboard.press('Control+s');await settle();
  assert.deepEqual(await page.evaluate(()=>JSON.parse(localStorage.getItem('nelinka-workshop-level-v2'))),fixture,'WebGPU playtest keeps the authored document');
  fs.mkdirSync(path.join(__dirname,'../../screenshots'),{recursive:true});
  await page.screenshot({path:path.join(__dirname,'../../screenshots/wgpu-high-dpi-water.png')});
  assert.deepEqual(errors,[]);
  console.log('PASS: WebGPU, instanced objects, water passes, 2x DPI, resize, playtest and save isolation');
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
