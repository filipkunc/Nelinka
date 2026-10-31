// Verify actual upload ranges/dependencies, and optionally compare frozen-time
// images against a separately served release baseline. No production debug API.
const {chromium} = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
(async () => {
  const webgpu = !process.argv.includes('--webgl');
  const dpr = Number(process.env.NELINKA_DPR || 1);
  const args = webgpu
    ? ['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=vulkan','--use-vulkan=swiftshader','--enable-features=Vulkan','--disable-vulkan-surface']
    : ['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader'];
  args.push(`--force-device-scale-factor=${dpr}`);
  const browser = await chromium.launch({headless:true,args});
  const output = process.env.NELINKA_CAPTURE_DIR || path.join(__dirname,'../../screenshots/batching');
  fs.mkdirSync(output,{recursive:true});
  try {
    const object = (id,kind,position,size,text='') => ({id,kind,position,size,travel:[0,0],period:6.5,speed:0,text});
    const burrow = JSON.parse(fs.readFileSync(path.join(__dirname,'../../levels/burrow.json')));
    burrow.spawn = [1550,720];
    const water = {version:8,name:'Batch dependency check',spawn:[300,500],exit:[1500,500],treats:[],
      surfaces:[{id:0,a:[-200,500],b:[1800,500],depth:500,material:'rock',one_way:false}],
      objects:[object(1,'cave_backdrop',[400,0],[1200,900]),object(2,'mine_lamp',[300,294],[40,100]),
        object(3,'mine_lamp',[650,250],[40,100]),object(4,'stone',[470,450],[75,30]),
        object(5,'water',[500,540],[400,120]),object(6,'waterfall',[470,200],[96,340]),
        object(7,'sign',[700,470],[100,90],'Painter order: žluťoučký kůň')]};
    const results = [];
    for (const [name,level] of [['burrow',burrow],['water',water]]) {
      const shots = [];
      const builds = process.env.NELINKA_BASELINE_URL
        ? [['before',process.env.NELINKA_BASELINE_URL],['after',process.env.NELINKA_URL || 'http://127.0.0.1:8795']]
        : [['after',process.env.NELINKA_URL || 'http://127.0.0.1:8795']];
      for (const [build,url] of builds) {
        const page = await browser.newPage({viewport:{width:1440,height:978},deviceScaleFactor:dpr});
        const errors = [];
        page.on('pageerror',e=>errors.push(e.message));
        page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
        await page.addInitScript(({level,instrument}) => {
          localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(level));
          // eframe's scene clock reads performance.now. Freeze cosmetic motion
          // while leaving the browser's event loop and frame scheduler running.
          performance.now = () => 10000;
          window.batchCheck = {frames:[],failures:[],device:false};
          if (!instrument) return;
          const request = GPUAdapter.prototype.requestDevice;
          GPUAdapter.prototype.requestDevice = async function(...args) {
            const d = await request.apply(this,args); window.batchCheck.device = true; return d;
          };
          const textureIds = new WeakMap(); let nextTextureId = 0;
          const views = new WeakMap(), binds = new WeakMap(), uploads = new WeakMap();
          const encoders = new WeakMap(), passes = new WeakMap(), buffers = new WeakMap();
          const wrap = (proto,name,fn) => {const original=proto[name];proto[name]=function(...args){return fn.call(this,original,args);};};
          wrap(GPUTexture.prototype,'createView',function(fn,args){const v=fn.apply(this,args);views.set(v,this);if(!textureIds.has(this))textureIds.set(this,nextTextureId++);return v;});
          wrap(GPUDevice.prototype,'createBindGroup',function(fn,args){const b=fn.apply(this,args);binds.set(b,args[0].entries);return b;});
          wrap(GPUQueue.prototype,'writeBuffer',function(fn,args){
            const [buffer,offset,data,dataOffset=0,size] = args;
            const unit = data.BYTES_PER_ELEMENT || 1;
            const bytes = new Uint8Array(data.buffer || data,(data.byteOffset || 0)+dataOffset*unit,size===undefined?data.byteLength-dataOffset*unit:size*unit);
            if(buffer.label==='Frame uniforms') {const copy=new Uint8Array(buffer.size);copy.set(bytes,offset);uploads.set(buffer,copy);}
            return fn.apply(this,args);
          });
          wrap(GPUDevice.prototype,'createCommandEncoder',function(fn,args){
            const e=fn.apply(this,args);if(args[0]?.label==='Nelinka command buffer')encoders.set(e,{passes:[],copies:0,last:null});return e;
          });
          wrap(GPUCommandEncoder.prototype,'copyTextureToTexture',function(fn,args){
            const f=encoders.get(this);
            if(f){f.copies++;if(f.last?.target!==args[0].texture)window.batchCheck.failures.push('snapshot precedes source render');f.snapshot=args[1].texture;}
            return fn.apply(this,args);
          });
          wrap(GPUCommandEncoder.prototype,'beginRenderPass',function(fn,args){
            const p=fn.apply(this,args),f=encoders.get(this);
            if(f){const target=views.get(args[0].colorAttachments[0].view);const entry={target,targetId:textureIds.get(target),size:[target.width,target.height],label:args[0].label,draws:0};f.passes.push(entry);f.last=entry;passes.set(p,{entry,frame:f});}
            return p;
          });
          wrap(GPURenderPassEncoder.prototype,'setBindGroup',function(fn,args){
            const p=passes.get(this);
            if(p){
              const [slot,bind,offsets=[]]=args,entries=binds.get(bind);
              if(slot===0 || slot===2){
                const b=entries[0].resource,offset=(b.offset||0)+(offsets[0]||0),bytes=uploads.get(b.buffer);
                if(!bytes)window.batchCheck.failures.push('missing frame upload');
                else {
                  const values=new Float32Array(bytes.buffer,offset,slot===0?4:32);
                  if(slot===0){p.entry.viewport=offset;p.entry.logical=Array.from(values);if(values[0]*values[3]!==p.entry.size[0] || values[1]*values[3]!==p.entry.size[1])window.batchCheck.failures.push('overwritten viewport');}
                  else {p.entry.water=offset;p.entry.kind=values[1];}
                }
              }
              if(slot===1 && p.entry.label==='Water' && views.get(entries[0].resource)!==p.frame.snapshot)window.batchCheck.failures.push('wrong water snapshot');
            }
            return fn.apply(this,args);
          });
          wrap(GPURenderPassEncoder.prototype,'drawIndexed',function(fn,args){const p=passes.get(this);if(p)p.entry.draws++;return fn.apply(this,args);});
          wrap(GPUCommandEncoder.prototype,'finish',function(fn,args){const b=fn.apply(this,args);buffers.set(b,encoders.get(this));return b;});
          wrap(GPUQueue.prototype,'submit',function(fn,args){
            for(const b of args[0]){const f=buffers.get(b);if(f && window.batchCheck.frames.length<20){window.batchCheck.frames.push({copies:f.copies,passes:f.passes.map(({target,...rest})=>rest)});}}
            return fn.apply(this,args);
          });
        },{level,instrument:webgpu && build==='after'});
        await page.goto(url);
        await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
        await page.waitForFunction(()=>Number(document.querySelector('canvas').dataset.frame)>12);
        const image = await page.screenshot({path:path.join(output,`${name}-${build}-${webgpu?'webgpu':'webgl'}-${dpr}.png`)});
        shots.push(image);
        assert.deepEqual(errors,[]);
        if(webgpu && build==='after') {
          const check = await page.evaluate(()=>window.batchCheck);
          assert.ok(check.device);
          assert.deepEqual(check.failures,[]);
          const startup=check.frames.find(f=>f.passes.filter(p=>p.size[0]===152).length>20);
          assert.ok(startup,'All palette thumbnails share the frame submission');
          const targets=startup.passes.filter(p=>p.size[0]<=512 && p.viewport!==undefined);
          assert.equal(new Set(targets.map(p=>p.viewport)).size,new Set(targets.map(p=>p.targetId)).size,'Each thumbnail/mask/resolve owns a uniform range');
          assert.ok(startup.passes.filter(p=>p.size[0]===256).length>=2,'Multiple lights resolve in the same submission');
          if(name==='water') {
            const f=check.frames.find(f=>f.copies>=2);
            assert.ok(f,'Both water and waterfall must snapshot the scene');
            const passes=f.passes.filter(p=>p.label==='Water');
            assert.equal(new Set(passes.map(p=>p.water)).size,passes.length,'Distinct water parameters');
            assert.ok(passes.some(p=>p.kind===0)&&passes.some(p=>p.kind===1));
          }
        }
        if(shots.length===2){
          const difference=await page.evaluate(async images=>{
            const pixels=[];
            for(const data of images){const im=new Image();im.src='data:image/png;base64,'+data;await im.decode();const c=document.createElement('canvas');c.width=im.width;c.height=im.height;const ctx=c.getContext('2d');ctx.drawImage(im,0,0);pixels.push(ctx.getImageData(0,0,c.width,c.height).data);}
            let sum=0,max=0,over2=0;
            for(let i=0;i<pixels[0].length;i++){const d=Math.abs(pixels[0][i]-pixels[1][i]);sum+=d;max=Math.max(max,d);if(d>2)over2++;}
            return {mean:sum/pixels[0].length,max,over2};
          },shots.map(b=>b.toString('base64')));
          // Tiny texture-coordinate rounding is allowed; missing/reordered art,
          // stale thumbnails or overwritten pass inputs change many pixels.
          assert.ok(difference.mean<0.05 && difference.over2<100,JSON.stringify({name,difference}));
          results.push({name,backend:webgpu?'WebGPU':'WebGL',dpr,...difference});
        }
        await page.close();
      }
    }
    console.log('PASS:',webgpu?'frame uploads, thumbnails, distinct lights, ordered water snapshots;':'',process.env.NELINKA_BASELINE_URL?'frozen-time visual comparison':'rendered scene checks',JSON.stringify(results));
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
