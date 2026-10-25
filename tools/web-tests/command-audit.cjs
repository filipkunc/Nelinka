// Fixed burrow command-count probe. Software WebGPU; these are not GPU timings.
// Complete frames require the fixture's four scene passes.
const { chromium } = require('@playwright/test');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
(async () => {
  const browser = await chromium.launch({headless:true,args:['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=vulkan','--use-vulkan=swiftshader','--enable-features=Vulkan','--disable-vulkan-surface']});
  try {
    const page = await browser.newPage({viewport:{width:1440,height:944},deviceScaleFactor:1});
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
    const level=JSON.parse(fs.readFileSync(path.join(__dirname,'../../levels/burrow.json'),'utf8'));
    level.spawn=[1550,720];
    level.objects=level.objects.filter(o=>o.kind!=='frog');
    await page.addInitScript(level=>{
      localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(level));
      window.audit={active:false,frames:{},adapter:null};
      const frame=()=>{
        if(!window.audit.active)return null;
        const id=document.querySelector('canvas').dataset.frame;
        return window.audit.frames[id] ||= {submits:0,passes:[],writes:0,writeBytes:0,bufferCreates:0,viewCreates:0,bindCreates:0};
      };
      const request=GPUAdapter.prototype.requestDevice;
      GPUAdapter.prototype.requestDevice=async function(...args){
        const info=this.info;
        window.audit.adapter={vendor:info.vendor,architecture:info.architecture,description:info.description};
        return request.apply(this,args);
      };
      const bindings=new WeakMap();
      const bind=GPUDevice.prototype.createBindGroup;
      GPUDevice.prototype.createBindGroup=function(desc){const b=bind.call(this,desc);const f=frame();if(f && desc.label!==undefined && !desc.label.startsWith('egui'))f.bindCreates++;bindings.set(b,views.get(desc.entries[0]?.resource));return b;};
      const views=new WeakMap(),passes=new WeakMap(),encoders=new WeakMap(),buffers=new WeakMap();
      const view=GPUTexture.prototype.createView;
      GPUTexture.prototype.createView=function(...args){const v=view.apply(this,args);const f=frame();if(f && this.label==='Artwork / scene target')f.viewCreates++;views.set(v,[this.width,this.height]);return v;};
      const createBuffer=GPUDevice.prototype.createBuffer;
      GPUDevice.prototype.createBuffer=function(desc){const b=createBuffer.call(this,desc);const f=frame();if(f && ['Cached drawing geometry','Cached drawing indices','Reusable drawing stream','Frame uniforms'].includes(desc.label))f.bufferCreates++;return b;};
      const create=GPUDevice.prototype.createCommandEncoder;
      GPUDevice.prototype.createCommandEncoder=function(...args){const e=create.apply(this,args);encoders.set(e,args[0]?.label==='Nelinka command buffer');return e;};
      const begin=GPUCommandEncoder.prototype.beginRenderPass;
      GPUCommandEncoder.prototype.beginRenderPass=function(desc){
        const p=begin.call(this,desc),f=encoders.get(this)?frame():null;
        if(f){
          const data={target:views.get(desc.colorAttachments[0].view),draws:0,instances:0,pipelineSets:0,redundantPipelineSets:0,textureSets:0,redundantTextureSets:0,geometrySets:0,redundantGeometrySets:0,indexSets:0,redundantIndexSets:0,breaks:{texture:0,geometry:0,pipeline:0},transitions:{}};
          f.passes.push(data);passes.set(p,{data});
        }
        return p;
      };
      for(const [name,field,total,redundant,slot] of [
        ['setPipeline','pipeline','pipelineSets','redundantPipelineSets',null],
        ['setBindGroup','texture','textureSets','redundantTextureSets',1],
        ['setVertexBuffer','geometry','geometrySets','redundantGeometrySets',0]
      ]){
        const original=GPURenderPassEncoder.prototype[name];
        GPURenderPassEncoder.prototype[name]=function(...args){
          const p=passes.get(this);
          if(p && (slot===null || args[0]===slot)){
            const value=args[slot===null?0:1];
            const range=name==='setVertexBuffer'?`${args[2]??0}:${args[3]??value.size}`:'';
            if(name==='setBindGroup')p.textureSize=bindings.get(value);
            if(name==='setVertexBuffer')p.geometrySize=value.size;
            p.range=range;p.data[total]++;
            if(p[field]===value && (field!=='geometry' || p.geometryRange===range))p.data[redundant]++;
            p[field]=value;if(field==='geometry')p.geometryRange=range;
          }
          return original.apply(this,args);
        };
      }
      const index=GPURenderPassEncoder.prototype.setIndexBuffer;
      GPURenderPassEncoder.prototype.setIndexBuffer=function(buffer,format,offset=0,size){
        const p=passes.get(this),range=`${format}:${offset}:${size??buffer.size-offset}`;
        if(p){p.data.indexSets++;if(p.index===buffer && p.indexRange===range)p.data.redundantIndexSets++;p.index=buffer;p.indexRange=range;}
        return index.call(this,buffer,format,offset,size);
      };
      const draw=GPURenderPassEncoder.prototype.drawIndexed;
      GPURenderPassEncoder.prototype.drawIndexed=function(...args){
        const p=passes.get(this);
        if(p){p.data.draws++;p.data.instances+=args[1]??1;
          if(p.previous){const changed=['texture','geometry','pipeline'].filter(key=>p[key]!==p.previous[key] || key==='geometry' && p.geometryRange!==p.previous.geometryRange);for(const key of changed)p.data.breaks[key]++;const name=changed.join('+')+': '+p.previous.textureSize+' / '+p.previous.geometrySize+' -> '+p.textureSize+' / '+p.geometrySize;p.data.transitions[name]=(p.data.transitions[name]||0)+1;}
          p.previous={texture:p.texture,geometry:p.geometry,pipeline:p.pipeline,geometryRange:p.geometryRange,textureSize:p.textureSize,geometrySize:p.geometrySize};
        }
        return draw.apply(this,args);
      };
      const finish=GPUCommandEncoder.prototype.finish;
      GPUCommandEncoder.prototype.finish=function(...args){const b=finish.apply(this,args);buffers.set(b,encoders.get(this));return b;};
      const submit=GPUQueue.prototype.submit;
      GPUQueue.prototype.submit=function(list){const f=frame();if(f && list.some(b=>buffers.get(b)))f.submits++;return submit.call(this,list);};
      const write=GPUQueue.prototype.writeBuffer;
      GPUQueue.prototype.writeBuffer=function(...args){
        const f=frame();if(f && ['Viewport','Reusable drawing stream','Reusable ripple parameters','Frame uniforms'].includes(args[0].label)){f.writes++;f.writeBytes+=args[4]??args[2].byteLength;}
        return write.apply(this,args);
      };
    },level);
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8795');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
    await page.locator('canvas').focus();
    await page.keyboard.press('Tab');
    await page.waitForFunction(()=>Number(document.querySelector('canvas').dataset.frame)>45);
    await page.evaluate(()=>window.audit.active=true);
    for(let i=0;i<8;i++){
      const key=i%2?'ArrowLeft':'ArrowRight';
      await page.keyboard.down(key);
      const start=await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(start=>Number(document.querySelector('canvas').dataset.frame)>Number(start)+5,start);
      await page.keyboard.up(key);
    }
    const data=await page.evaluate(()=>{window.audit.active=false;return window.audit;});
    assert.deepEqual(errors,[]);
    assert.ok(data.adapter);
    const frames=Object.values(data.frames).slice(1,-1).filter(f=>f.passes.filter(p=>p.target[0]>512).length===4);
    assert.ok(frames.length>20, 'Need enough complete frames for the audit');
    const summary={viewport:[1440,944],dpr:1,adapter:data.adapter,frames:frames.length,groups:{},categories:{}};
    for(const f of frames){
      const masks=f.passes.filter(p=>p.target[0]===512&&p.target[1]===512).length;
      const key=String(masks),g=summary.groups[key] ||= {frames:0,submits:0,passes:0,draws:0,writes:0,writeBytes:0,bufferCreates:0,viewCreates:0,bindCreates:0};
      g.frames++;for(const k of ['submits','writes','writeBytes','bufferCreates','viewCreates','bindCreates'])g[k]+=f[k];
      g.passes+=f.passes.length;
      for(const p of f.passes){
        g.draws+=p.draws;
        const name=p.target[0]===512&&p.target[1]===512?'shadow mask':p.target[0]===256&&p.target[1]===256?'light resolve':'scene';
        const c=summary.categories[name] ||= {passes:0,draws:0,instances:0,pipelineSets:0,redundantPipelineSets:0,textureSets:0,redundantTextureSets:0,geometrySets:0,redundantGeometrySets:0,indexSets:0,redundantIndexSets:0,breaks:{texture:0,geometry:0,pipeline:0},transitions:{}};
        c.passes++;for(const k of Object.keys(p))if(typeof p[k]==='number')c[k]+=p[k];
        for(const k of Object.keys(p.breaks))c.breaks[k]+=p.breaks[k];
        for(const [k,v] of Object.entries(p.transitions))c.transitions[k]=(c.transitions[k]||0)+v;
      }
    }
    if(process.argv.includes('--check')) {
      for(const f of frames) {
        assert.equal(f.submits,1,'One game submission per complete frame');
        assert.ok(f.writes>=2 && f.writes<=4,'At most one upload per nonempty frame stream');
        const scene=f.passes.filter(p=>p.target[0]>512);
        assert.ok(scene.reduce((sum,p)=>sum+p.draws,0)<100,'Keep glyph and geometry batching effective in the burrow fixture');
        for(const p of f.passes) for(const k of ['redundantPipelineSets','redundantTextureSets','redundantGeometrySets','redundantIndexSets']) assert.equal(p[k],0,k);
      }
    }
    fs.writeFileSync(process.env.NELINKA_AUDIT_OUTPUT || '/tmp/nelinka-webgpu-command-audit.json',JSON.stringify({summary,frames},null,2));
    console.log(JSON.stringify(summary,null,2));
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
