// Verify real rendered floor shadows, independently of the headless visibility tests.
const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const key='nelinka-workshop-level-v2';
(async()=>{
 const webgpu=process.env.NELINKA_LIGHT_WEBGPU==='1'||process.argv.includes('--webgpu');
 const args=webgpu?['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=vulkan','--use-vulkan=swiftshader','--enable-features=Vulkan','--disable-vulkan-surface']:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader'];
 const browser=await chromium.launch({headless:true,args});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:944}});
  if(webgpu) await page.addInitScript(()=>{
   window.lightingWebGPU=false;
   if(typeof GPUAdapter!=='undefined') {
    const request=GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice=async function(...args){const device=await request.apply(this,args);window.lightingWebGPU=true;return device;};
   }
  });
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
  const object=(id,kind,position,size)=>({id,kind,position,size,travel:[0,0],period:6.5,speed:0,text:''});
  const level={version:7,name:'Soft shadow check',spawn:[300,500],exit:[1600,500],treats:[],objects:[object(1,'cave_backdrop',[400,0],[1200,900]),object(2,'mine_lamp',[300,294],[40,100])],surfaces:[{id:0,a:[-200,500],b:[1800,500],depth:500,material:'rock',one_way:false}]};
  await page.addInitScript(({key,level})=>localStorage.setItem(key,JSON.stringify(level)),{key,level});
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
  if(webgpu) assert.equal(await page.evaluate(()=>window.lightingWebGPU),true,'Must exercise actual WebGPU');
  const settle=async()=>{const frame=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>Number(document.querySelector('canvas').dataset.frame)>=Number(f)+3,frame);};
  const load=async fixture=>{await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});await page.mouse.click(177,59);await settle();};
  const dir=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(dir,{recursive:true});
  // Canvas center (832,476), editor center (400,420), zoom 1.4, HTML bar 44.
  // Sample inside the floor at world (300,530), behind the dog's silhouette.
  const sample=async name=>{
   const png=await page.screenshot({path:path.join(dir,name+'.png')});
   return page.evaluate(async png=>{
    const image=new Image();image.src='data:image/png;base64,'+png;await image.decode();
    const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;
    const ctx=canvas.getContext('2d');ctx.drawImage(image,0,0);
    const pixels=ctx.getImageData(688,670,8,8).data;
    let sum=0;for(let i=0;i<pixels.length;i+=4)sum+=pixels[i];return sum/(pixels.length/4);
   },png.toString('base64'));
  };
  await settle();
  const shadow=await sample('lighting-dog-shadow');
  await load({...level,spawn:[480,500]});
  const lit=await sample('lighting-dog-moved');
  assert.ok(lit>shadow+5,`Moving the dog should uncover the floor: shadow=${shadow}, lit=${lit}`);
  // Another object must block the same light, and removal must restore it.
  await load({...level,spawn:[480,500],objects:[...level.objects,object(3,'stone',[300,450],[75,30])]});
  const stone=await sample('lighting-stone-shadow');
  assert.ok(lit>stone+5,`Stone should cast a floor shadow: stone=${stone}, lit=${lit}`);
  // Repeated identical frames must not pulse; subpixel caster motion must not
  // make a distant floor patch flash. The camera and emitter stay fixed.
  const motion=[];
  for(let i=0;i<10;i++) {
   await load({...level,spawn:[480,500],objects:[...level.objects,object(3,'stone',[278+i*0.25,450],[40,30])]});
   motion.push(await sample('lighting-motion-'+i));
  }
  const largest=Math.max(...motion.slice(1).map((v,i)=>Math.abs(v-motion[i])));
  assert.ok(Math.max(...motion)-Math.min(...motion)>1,`Motion fixture must sweep a shadow edge: ${motion}`);
  assert.ok(largest<8,`Small caster movement flashed the floor: ${motion}`);
  const still=await sample('lighting-still');
  assert.ok(Math.abs(still-motion.at(-1))<0.1,'Stationary lighting should not flicker');
  assert.deepEqual(errors,[]);
  console.log(`PASS: dog movement uncovers light; stone casts shadow (${shadow.toFixed(1)} / ${lit.toFixed(1)} / ${stone.toFixed(1)}); largest motion step ${largest.toFixed(2)}; ${webgpu?'WebGPU':'WebGL'}`);
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
