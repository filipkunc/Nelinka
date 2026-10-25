// Optional matched release-build probe. Whole-frame software-rendered cadence,
// not hardware GPU time. Keep other browser tests/builds idle while measuring.
const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
(async () => {
  const webgpu = process.argv.includes('--webgpu');
  const dpr = Number(process.env.NELINKA_DPR || 1);
  const args = webgpu
    ? ['--enable-unsafe-webgpu','--enable-unsafe-swiftshader','--use-angle=vulkan','--use-vulkan=swiftshader','--enable-features=Vulkan','--disable-vulkan-surface']
    : ['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader'];
  args.push(`--force-device-scale-factor=${dpr}`);
  const browser = await chromium.launch({headless:true,args});
  try {
    const builds = process.env.NELINKA_BASELINE_URL
      ? [['before',process.env.NELINKA_BASELINE_URL],['after',process.env.NELINKA_URL || 'http://127.0.0.1:8766']]
      : [['current',process.env.NELINKA_URL || 'http://127.0.0.1:8765']];
    for (let repeat=0; repeat<Number(process.env.NELINKA_REPEATS || 1); repeat++) {
      // Reverse the order on alternate runs to expose warm-up/order effects.
      for (const [build,url] of repeat%2 ? [...builds].reverse() : builds) {
        for (const mode of (process.env.NELINKA_MODES || 'unlit,static,moving').split(',')) {
          assert.ok(['unlit','static','moving'].includes(mode), 'Unknown benchmark scene');
          const page = await browser.newPage({viewport:{width:1440,height:944},deviceScaleFactor:dpr});
          const errors=[];
          page.on('pageerror', e=>errors.push(e.message));
          page.on('console', m=>{if(m.type()==='error')errors.push(m.text());});
          const level=JSON.parse(fs.readFileSync(path.join(__dirname,'../../levels/burrow.json')));
          level.spawn=[1550,720];
          // Keep the dog safely on the lower floor; hazards must not respawn it
          // and change the camera partway through the measured scene.
          level.objects=level.objects.filter(o=>o.kind!=='frog' && (mode!=='unlit' || o.kind!=='mine_lamp'));
          await page.addInitScript(({level,webgpu})=>{
            localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(level));
            window.probeWebGPU=false;
            window.probeAdapter=null;
            const getContext=HTMLCanvasElement.prototype.getContext;
            HTMLCanvasElement.prototype.getContext=function(...args){
              const context=getContext.apply(this,args);
              if(context && args[0]==='webgl2') {
                const info=context.getExtension('WEBGL_debug_renderer_info');
                window.probeAdapter=info?context.getParameter(info.UNMASKED_RENDERER_WEBGL):context.getParameter(context.RENDERER);
              }
              return context;
            };
            if(webgpu && typeof GPUAdapter!=='undefined') {
              const request=GPUAdapter.prototype.requestDevice;
              GPUAdapter.prototype.requestDevice=async function(...args){const d=await request.apply(this,args);window.probeWebGPU=true;window.probeAdapter={vendor:this.info.vendor,architecture:this.info.architecture,description:this.info.description};return d;};
            }
          },{level,webgpu});
          await page.goto(url);
          await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
          await page.waitForFunction(dpr=>document.querySelector('canvas').width===1440*dpr,dpr);
          if(webgpu) assert.equal(await page.evaluate(()=>window.probeWebGPU),true);
          await page.locator('canvas').focus();
          // Static mode exercises the unchanged world-space cache in the editor.
          if(mode!=='static') await page.keyboard.press('Tab');
          const result=await page.evaluate(({mode,count,raw})=>new Promise((resolve,reject)=>{
            const canvas=document.querySelector('canvas'), times=[];
            const timeout=setTimeout(()=>reject(new Error('Frame probe timed out')),120000);
            let frame=Number(canvas.dataset.frame),last=performance.now(),seen=0,held=null;
            const key=(code,type)=>canvas.dispatchEvent(new KeyboardEvent(type,{key:code,code,bubbles:true}));
            function sample(now) {
              const current=Number(canvas.dataset.frame),delta=current-frame;
              if(delta>0) {
                if(seen>=30) times.push((now-last)/delta);
                seen+=delta;frame=current;last=now;
                if(mode==='moving') {
                  const next=Math.floor(seen/6)%2 ? 'ArrowLeft' : 'ArrowRight';
                  if(next!==held) {if(held)key(held,'keyup');key(next,'keydown');held=next;}
                }
                if(times.length>=count) {
                  clearTimeout(timeout);
                  if(held)key(held,'keyup');
                  const sorted=[...times].sort((a,b)=>a-b);
                  resolve({mean:times.reduce((a,b)=>a+b)/times.length,median:sorted[Math.floor(sorted.length/2)],p95:sorted[Math.ceil(sorted.length*.95)-1],sampleCount:times.length,...(raw?{samples:times}:{})});return;
                }
              }
              requestAnimationFrame(sample);
            }
            requestAnimationFrame(sample);
          }),{mode,count:Number(process.env.NELINKA_SAMPLES || 120),raw:process.env.NELINKA_RAW_SAMPLES==='1'});
          assert.deepEqual(errors,[]);
          const metadata=await page.evaluate(()=>({adapter:window.probeAdapter,canvas:[document.querySelector('canvas').width,document.querySelector('canvas').height]}));
          assert.ok(metadata.adapter,'Record the actual rendering adapter');
          console.log(JSON.stringify({build,repeat,mode,backend:webgpu?'SwiftShader WebGPU':'SwiftShader WebGL',browser:browser.version(),dpr,...metadata,...result}));
          await page.close();
        }
      }
    }
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exit(1);});
