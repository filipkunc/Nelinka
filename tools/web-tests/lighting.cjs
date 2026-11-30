// Verify real rendered floor shadows, independently of the headless projection tests.
const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const key='nelinka-workshop-level-v2';
(async()=>{
 const webgpu=process.env.NELINKA_LIGHT_WEBGPU==='1'||process.argv.includes('--webgpu');
 const dpr=Number(process.env.NELINKA_DPR||1);
 const args=webgpu?['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-vulkan=swiftshader','--enable-features=Vulkan,WebGPU']:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader'];
 args.push(`--force-device-scale-factor=${dpr}`);
 const browser=await chromium.launch({...(webgpu?{channel:'chromium'}:{}),headless:true,args});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978},deviceScaleFactor:dpr});
  await page.route('**/favicon.ico',route=>route.fulfill({status:204}));
  await page.addInitScript(()=>{
   window.lightResolves=0;
   // Count actual 256x256 offscreen light passes, independently of F10 stats.
   if(typeof GPUTexture!=='undefined' && typeof GPUCommandEncoder!=='undefined') {
    const masks=new WeakSet(),view=GPUTexture.prototype.createView;
    GPUTexture.prototype.createView=function(...args){const result=view.apply(this,args);if(this.width===256 && this.height===256)masks.add(result);return result;};
    const begin=GPUCommandEncoder.prototype.beginRenderPass;
    GPUCommandEncoder.prototype.beginRenderPass=function(desc){if(desc.colorAttachments.some(a=>a && masks.has(a.view)))window.lightResolves++;return begin.call(this,desc);};
   }
   if(typeof WebGL2RenderingContext!=='undefined') {
    const sizes=new WeakMap(),proto=WebGL2RenderingContext.prototype;
    const viewport=proto.viewport,draw=proto.drawElementsInstanced;
    proto.viewport=function(x,y,w,h){sizes.set(this,[w,h]);return viewport.call(this,x,y,w,h);};
    proto.drawElementsInstanced=function(...args){const size=sizes.get(this);if(size?.[0]===256 && size?.[1]===256)window.lightResolves++;return draw.apply(this,args);};
   }
  });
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
  const level={version:8,name:'Soft shadow check',spawn:[300,500],exit:[1600,500],treats:[],objects:[object(1,'cave_backdrop',[400,0],[1200,900]),object(2,'mine_lamp',[300,294],[40,100])],surfaces:[{id:0,a:[-200,500],b:[1800,500],depth:500,material:'rock',one_way:false}]};
  await page.addInitScript(({key,level})=>localStorage.setItem(key,JSON.stringify(level)),{key,level});
  await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
  if(webgpu) assert.equal(await page.evaluate(()=>window.lightingWebGPU),true,'Must exercise actual WebGPU');
  const canvasTop=(await page.locator('canvas').boundingBox()).y;
  const settle=async()=>{const frame=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>Number(document.querySelector('canvas').dataset.frame)>=Number(f)+3,frame);};
  const load=async fixture=>{await page.evaluate(({key,fixture})=>localStorage.setItem(key,JSON.stringify(fixture)),{key,fixture});await page.mouse.click(177,canvasTop+15);await settle();};
  const dir=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(dir,{recursive:true});
  // Canvas center (832,476), editor center (400,420), zoom 1.4, HTML toolbar and tabs 78.
  // Sample inside the floor at world (300,530), behind the dog's silhouette.
  const sample=async name=>{
   const png=await page.screenshot({path:path.join(dir,name+'.png')});
   return page.evaluate(async ({png,canvasTop})=>{
    const image=new Image();image.src='data:image/png;base64,'+png;await image.decode();
    const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;
    const ctx=canvas.getContext('2d');ctx.drawImage(image,0,0);
    const dpr=devicePixelRatio;
    const pixels=ctx.getImageData(688*dpr,(canvasTop+626)*dpr,8*dpr,8*dpr).data;
    let sum=0;for(let i=0;i<pixels.length;i+=4)sum+=pixels[i];return sum/(pixels.length/4);
   },{png:png.toString('base64'),canvasTop});
  };
  await settle();
  assert.equal(await page.locator('canvas').evaluate(c=>c.width),1440*dpr,'Canvas must use the requested physical pixel density');
  const shadow=await sample('lighting-dog-shadow');
  await load({...level,spawn:[480,500]});
  const lit=await sample('lighting-dog-moved');
  assert.ok(lit>shadow+5,`Moving the dog should uncover the floor: shadow=${shadow}, lit=${lit}`);
  // Another object must block the same light, and removal must restore it.
  await load({...level,spawn:[480,500],objects:[...level.objects,object(3,'stone',[300,450],[75,30])]});
  const stone=await sample('lighting-stone-shadow');
  assert.ok(lit>stone+5,`Stone should cast a floor shadow: stone=${stone}, lit=${lit}`);
  await load({...level,spawn:[480,500],objects:[...level.objects,object(3,'stone',[300,450],[75,30]),object(4,'stone',[300,450],[75,30])]});
  const overlap=await sample('lighting-overlapping-shadows');
  assert.ok(Math.abs(overlap-stone)<0.1,'Overlapping casters must not compound shadow darkness');
  // A second lamp illuminates the patch shadowed from the first lamp.
  const twoLamps={...level,objects:[...level.objects,object(3,'mine_lamp',[450,294],[40,100]),object(4,'stone',[390,490],[45,30])]};
  await load(twoLamps);
  const filled=await sample('lighting-two-lamps');
  assert.ok(filled>shadow+5,`Another lamp should fill the shadow: shadow=${shadow}, filled=${filled}`);
  await load({...level,objects:[level.objects[0],object(2,'mine_lamp',[450,294],[40,100])]});
  const relocated=await sample('lighting-lamp-moved');
  assert.ok(relocated>shadow+5,'Moving the lamp must change the projection direction');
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
  const resolves=await page.evaluate(()=>window.lightResolves);
  assert.ok(resolves>0,'Must exercise the offscreen shadow resolve');
  await settle();
  assert.equal(await page.evaluate(()=>window.lightResolves),resolves,'Unchanged scene reuses the light texture');
  await page.mouse.move(850,460);await page.mouse.down({button:'middle'});
  await page.mouse.move(900,490,{steps:5});await page.mouse.up({button:'middle'});await settle();
  await page.mouse.wheel(0,-100);await settle();
  await page.setViewportSize({width:1200,height:850});await settle();
  assert.equal(await page.evaluate(()=>window.lightResolves),resolves,'Pan, zoom and resize must not rebuild world-space light textures');
  await load({...level,spawn:[480,500]});
  assert.ok(await page.evaluate(()=>window.lightResolves)>resolves,'Removing a caster must invalidate the cached light texture');
  await page.locator('canvas').focus();await page.keyboard.press('F10');await settle();
  await page.screenshot({path:path.join(dir,`lighting-performance-${webgpu?'webgpu':'webgl'}.png`)});
  await page.keyboard.press('F10');await settle();
  // Remove/re-add all lights to exercise target release and resource reuse.
  await load({...level,objects:[level.objects[0]]});
  const removed=await page.evaluate(()=>window.lightResolves);
  await settle();
  assert.equal(await page.evaluate(()=>window.lightResolves),removed);
  await load(level);
  assert.ok(await page.evaluate(()=>window.lightResolves)>removed);
  assert.deepEqual(errors,[]);
  console.log(`PASS: dog/stone shadows (${shadow.toFixed(1)} / ${lit.toFixed(1)} / ${stone.toFixed(1)}); overlapping shadows; two lamps (${filled.toFixed(1)}); moving lamp; largest motion step ${largest.toFixed(2)}; cache and target reuse; ${webgpu?'WebGPU':'WebGL'}`);
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
