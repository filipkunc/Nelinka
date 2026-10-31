// Local WebGPU diagnostic, not a timing assertion. API instrumentation adds cost.
// NELINKA_HARDWARE=1 uses Chromium's default adapter; otherwise use SwiftShader.
// NELINKA_HEADED=1 opens an isolated browser window (useful for hardware runs).
// NELINKA_MODE=static|moving|traverse|unlit; output includes raw submission gaps.
const {chromium} = require('@playwright/test');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');

(async () => {
  const mode = process.env.NELINKA_MODE || 'moving';
  assert.ok(['static', 'moving', 'traverse', 'unlit'].includes(mode));
  const hardware = process.env.NELINKA_HARDWARE === '1';
  const headed = process.env.NELINKA_HEADED === '1';
  const browser = await chromium.launch({headless:!headed, args: hardware
    ? ['--enable-unsafe-webgpu']
    : ['--enable-unsafe-webgpu', '--enable-unsafe-swiftshader', '--use-angle=vulkan',
      '--use-vulkan=swiftshader', '--enable-features=Vulkan', '--disable-vulkan-surface']});
  try {
    const dpr = Number(process.env.NELINKA_DPR || 1);
    const page = await browser.newPage({viewport:{width:1440,height:978},deviceScaleFactor:dpr});
    await page.route('**/favicon.ico', route => route.fulfill({status:204}));
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    const level = JSON.parse(fs.readFileSync(path.join(__dirname, '../../levels/burrow.json')));
    level.spawn = [1550,720];
    level.objects = level.objects.filter(o => o.kind !== 'frog' && (mode !== 'unlit' || o.kind !== 'mine_lamp'));
    await page.addInitScript(level => {
      localStorage.setItem('nelinka-workshop-level-v2', JSON.stringify(level));
      const audit = window.spikeAudit = {active:false, frames:[], longTasks:[], adapter:null};
      const byFrame = new Map(), encoders = new WeakSet(), commands = new WeakSet();
      const frame = () => {
        if (!audit.active) return null;
        const id = document.querySelector('canvas')?.dataset.frame;
        if (!byFrame.has(id)) {
          const f = {id, masks:0, resolves:0, passes:0, bufferBytes:0, textures:[], buffers:[], apiMs:0};
          byFrame.set(id, f); audit.frames.push(f);
        }
        return byFrame.get(id);
      };
      const raf = window.requestAnimationFrame;
      window.requestAnimationFrame = function(callback) {
        return raf.call(this, time => {
          const f = frame(), start = performance.now(), submission = f?.submittedAt;
          try { return callback(time); }
          finally {
            if (f && f.submittedAt !== submission) {
              f.callbackStart = start;
              f.callbackMs = performance.now() - start;
            }
          }
        });
      };
      const wrap = (proto, name, after) => {
        const original = proto[name];
        proto[name] = function(...args) {
          const f = frame(), start = performance.now();
          const result = original.apply(this,args);
          if (f) f.apiMs += performance.now() - start;
          after?.(this,args,result,f);
          return result;
        };
      };
      const request = GPUAdapter.prototype.requestDevice;
      GPUAdapter.prototype.requestDevice = async function(...args) {
        audit.adapter = {vendor:this.info.vendor, architecture:this.info.architecture, description:this.info.description};
        return request.apply(this,args);
      };
      wrap(GPUDevice.prototype, 'createTexture', (_,args,texture,f) => {
        if (f) f.textures.push([texture.width,texture.height,args[0].label]);
      });
      wrap(GPUDevice.prototype, 'createBuffer', (_,args,buffer,f) => {
        if (f) f.buffers.push({size:buffer.size,label:args[0].label});
      });
      wrap(GPUQueue.prototype, 'writeBuffer', (_,args,__,f) => {
        if (f) f.bufferBytes += (args[4] === undefined ? args[2].byteLength - (args[3] || 0)*(args[2].BYTES_PER_ELEMENT || 1) : args[4]*(args[2].BYTES_PER_ELEMENT || 1));
      });
      const views = new WeakMap();
      wrap(GPUTexture.prototype, 'createView', (texture,_,view) => views.set(view,[texture.width,texture.height]));
      wrap(GPUDevice.prototype, 'createCommandEncoder', (_,args,encoder) => {
        if (args[0]?.label === 'Nelinka command buffer') encoders.add(encoder);
      });
      wrap(GPUCommandEncoder.prototype, 'beginRenderPass', (encoder,args,_,f) => {
        if (!f || !encoders.has(encoder)) return;
        f.passes++;
        const size = views.get(args[0].colorAttachments[0].view);
        if (size?.[0] === 512 && size[1] === 512) f.masks++;
        if (size?.[0] === 256 && size[1] === 256) f.resolves++;
      });
      wrap(GPUCommandEncoder.prototype, 'finish', (encoder,_,buffer) => {
        if (encoders.has(encoder)) commands.add(buffer);
      });
      wrap(GPUQueue.prototype, 'submit', (_,args,__,f) => {
        if (f && args[0].some(b => commands.has(b))) f.submittedAt = performance.now();
      });
      new PerformanceObserver(list => {
        if (audit.active) audit.longTasks.push(...list.getEntries().map(e => ({start:e.startTime,duration:e.duration})));
      }).observe({type:'longtask',buffered:false});
    }, level);
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8795');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
    await page.locator('canvas').focus();
    if (mode !== 'static') await page.keyboard.press('Tab');
    await page.waitForFunction(() => Number(document.querySelector('canvas').dataset.frame) > 60);
    const metadata = await page.evaluate(() => ({devicePixelRatio:window.devicePixelRatio,
      canvas:[document.querySelector('canvas').width,document.querySelector('canvas').height]}));
    await page.evaluate(() => {window.spikeAudit.active = true;});
    const count = Number(process.env.NELINKA_SAMPLES || 360);
    let held;
    for (let i=0; i<count; i+=6) {
      if (mode !== 'static') {
        const next = Math.floor(i/(mode === 'traverse' ? 120 : 6))%2 ? 'ArrowLeft' : 'ArrowRight';
        if (next !== held) {if (held) await page.keyboard.up(held); await page.keyboard.down(next); held = next;}
      }
      const start = await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(start => Number(document.querySelector('canvas').dataset.frame) >= Number(start)+6,start);
    }
    if (held) await page.keyboard.up(held);
    const audit = await page.evaluate(() => {window.spikeAudit.active=false; return window.spikeAudit;});
    assert.ok(audit.adapter, 'WebGPU must actually be active');
    assert.deepEqual(errors, []);
    const submitted = audit.frames.filter(f => f.submittedAt !== undefined);
    // Gap follows this frame's submission; it is NOT isolated CPU or GPU time.
    const frames = submitted.slice(0,-1).map((f,i) => ({...f,gapMs:submitted[i+1].submittedAt-f.submittedAt,
      nextMasks:submitted[i+1].masks,nextTextures:submitted[i+1].textures.length,nextBuffers:submitted[i+1].buffers.length,
      nextCallbackMs:submitted[i+1].callbackMs,
      betweenCallbacksMs: f.callbackStart !== undefined && submitted[i+1].callbackStart !== undefined
        ? submitted[i+1].callbackStart - f.callbackStart - f.callbackMs : undefined}));
    const summary = list => {
      if (!list.length) return {count:0};
      const gaps = list.map(f => f.gapMs).sort((a,b) => a-b);
      return {count:list.length,mean:gaps.reduce((a,b)=>a+b,0)/gaps.length,
        median:gaps[Math.floor(gaps.length*.5)],p95:gaps[Math.ceil(gaps.length*.95)-1],
        p99:gaps[Math.ceil(gaps.length*.99)-1],max:gaps.at(-1)};
    };
    const result = {mode,hardwareRequested:hardware,headed,browser:browser.version(),dpr,...metadata,adapter:audit.adapter,
      summary:summary(frames),allocating:summary(frames.filter(f=>f.textures.length||f.buffers.length||f.nextTextures||f.nextBuffers)),
      byMasks:Object.fromEntries([...new Set(frames.map(f=>f.masks))].map(n=>[n,summary(frames.filter(f=>f.masks===n))])),
      worst:[...frames].sort((a,b)=>b.gapMs-a.gapMs).slice(0,10),longTasks:audit.longTasks,frames};
    const output = process.env.NELINKA_OUTPUT || `/tmp/nelinka-lighting-spikes-${mode}.json`;
    fs.writeFileSync(output,JSON.stringify(result,null,2));
    console.log(JSON.stringify({output,...result,frames:undefined,worst:undefined,longTasks:result.longTasks.length},null,2));
  } finally {await browser.close();}
})().catch(e => {console.error(e);process.exit(1);});
