// Compare the real refraction with an isolated shader control, and verify that
// copying only the dog's neighborhood exactly matches a full scene snapshot.
const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
(async()=>{
 const dpr=Number(process.env.NELINKA_DPR||1);
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=vulkan','--use-vulkan=swiftshader','--enable-features=Vulkan','--disable-vulkan-surface',`--force-device-scale-factor=${dpr}`]});
 const dir=path.join(__dirname,'../../screenshots/waterfall');fs.mkdirSync(dir,{recursive:true});
 try {
  const object=(id,kind,position,size)=>({id,kind,position,size,travel:[0,0],period:6.5,speed:0,text:''});
  const fixture={version:8,name:'Refraction verification',spawn:[440,500],exit:[1800,500],treats:[],
   surfaces:[{id:0,a:[-300,500],b:[2000,500],depth:400,material:'grass',one_way:false}],
   objects:[object(1,'waterfall',[440,210],[140,290]),object(2,'water',[440,510],[420,130])]};
  const shots={};
  for(const mode of ['local','full','dry']) {
   const page=await browser.newPage({viewport:{width:1440,height:944},deviceScaleFactor:dpr});
   const errors=[];
   page.on('pageerror',e=>errors.push(e.message));
   page.on('console',m=>{if((m.type()==='error'||m.type()==='warning')&&!errors.includes(m.text())&&errors.length<16)errors.push(m.text());});
   await page.addInitScript(({fixture,mode})=>{
    localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(fixture));
    window.refractionClock=10000;performance.now=()=>window.refractionClock;
    window.refractionCheck={device:false,stubbed:false,patches:[]};
    const request=GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice=async function(...args){const d=await request.apply(this,args);d.addEventListener('uncapturederror',e=>console.error(e.error.message));window.refractionCheck.device=true;return d;};
    const shader=GPUDevice.prototype.createShaderModule;
    GPUDevice.prototype.createShaderModule=function(desc){
     const target='return vec4(scene(screen+bend*mask*feather),1.);';
     if(mode==='dry' && desc.code.includes(target)) {
      desc={...desc,code:desc.code.replace(target,'return vec4(scene(screen),1.);')};
      window.refractionCheck.stubbed=true;
     }
     return shader.call(this,desc);
    };
    const copy=GPUCommandEncoder.prototype.copyTextureToTexture;
    GPUCommandEncoder.prototype.copyTextureToTexture=function(source,destination,size){
     const width=size.width??size[0],height=size.height??size[1];
     if(width<source.texture.width || height<source.texture.height) {
      window.refractionCheck.patches.push({width,height,fullWidth:source.texture.width,fullHeight:source.texture.height});
      if(mode==='full') {source={...source,origin:[0,0,0]};destination={...destination,origin:[0,0,0]};size=[source.texture.width,source.texture.height,1];}
     }
     return copy.call(this,source,destination,size);
    };
   },{fixture,mode});
   await page.goto(process.env.NELINKA_URL||'http://127.0.0.1:8765');
   await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
   const settle=async()=>{const n=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(n=>+document.querySelector('canvas').dataset.frame>=+n+3,n);};
   const step=async()=>{await page.evaluate(()=>window.refractionClock+=50);await settle();};
   await settle();await page.locator('canvas').focus();
   await page.keyboard.down('Tab');await step();await page.keyboard.up('Tab');
   for(let i=0;i<10;i++)await step();
   shots[mode]=await page.screenshot({path:path.join(dir,`refraction-${mode}-${dpr}.png`)});
   const check=await page.evaluate(()=>window.refractionCheck);
   assert.ok(check.device,'Must exercise WebGPU');
   assert.ok(check.patches.length>0,'The dog uses a local scene copy');
   assert.ok(check.patches.every(p=>p.width*p.height<p.fullWidth*p.fullHeight*0.06),'Refraction copies only the dog neighborhood');
   if(mode==='dry')assert.ok(check.stubbed,'Control disables only dog refraction');
   assert.deepEqual(errors,[]);
   if(mode==='dry') {
    const diff=await page.evaluate(async ({wet,dry})=>{
     const pixels=[];
     for(const png of [wet,dry]){const im=new Image();im.src='data:image/png;base64,'+png;await im.decode();const c=document.createElement('canvas');c.width=im.width;c.height=im.height;const ctx=c.getContext('2d');ctx.drawImage(im,0,0);pixels.push(ctx.getImageData(0,0,c.width,c.height));}
     let dog=0,outside=0;
     const {width,height}=pixels[0],dpr=devicePixelRatio;
     for(let y=0;y<height;y++)for(let x=0;x<width;x++){
      const i=(y*width+x)*4;let difference=0;for(let c=0;c<3;c++)difference=Math.max(difference,Math.abs(pixels[0].data[i+c]-pixels[1].data[i+c]));
      if(difference<=4)continue;
      if(x>550*dpr&&x<700*dpr&&y>550*dpr&&y<650*dpr)dog++;
      if(x<500*dpr||x>750*dpr||y<510*dpr||y>690*dpr)outside++;
     }
     return {dog,outside};
    },{wet:shots.local.toString('base64'),dry:shots.dry.toString('base64')});
    assert.ok(diff.dog>200*dpr*dpr,`Refraction must move visible dog pixels: ${JSON.stringify(diff)}`);
    assert.equal(diff.outside,0,'Dog pass leaves distant scenery and UI unchanged');
    console.log('Dog refraction pixel differences:',diff);
   }
   await page.close();
  }
  assert.ok(shots.local.equals(shots.full),'Local snapshot must render exactly like a full snapshot, with no stale pixels');
  console.log(`PASS: visible dog refraction, bounded scene copies, exact full-copy equivalence at ${dpr}x DPI`);
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
