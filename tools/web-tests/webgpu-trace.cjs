// Capture a Chrome/Perfetto trace without per-frame JS/API instrumentation.
// Uses an isolated visible Chromium window and its default GPU adapter.
// Serve the release dist/ locally before running. No traces leave this machine.
// NELINKA_MODE=static|idle|moving|unlit|minimal; NELINKA_SECONDS=12; NELINKA_TRACE=path
// NELINKA_BROWSER_ARGS is an optional JSON array for isolated backend comparisons.
const {chromium} = require('@playwright/test');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');

(async () => {
  const mode = process.env.NELINKA_MODE || 'static';
  assert.ok(['static','idle','moving','unlit','minimal'].includes(mode));
  const seconds = Number(process.env.NELINKA_SECONDS || 12);
  assert.ok(Number.isFinite(seconds) && seconds > 0 && seconds <= 60);
  const output = path.resolve(process.env.NELINKA_TRACE || `/tmp/nelinka-${mode}.pftrace`);
  fs.mkdirSync(path.dirname(output),{recursive:true});
  const extraArgs = JSON.parse(process.env.NELINKA_BROWSER_ARGS || '[]');
  assert.ok(Array.isArray(extraArgs) && extraArgs.every(a => typeof a === 'string'));
  const browser = await chromium.launch({headless:false,args:['--enable-unsafe-webgpu',...extraArgs]});
  try {
    const page = await browser.newPage({viewport:{width:1440,height:944}});
    await page.route('**/favicon.ico', route => route.fulfill({status:204}));
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {if(m.type()==='error') errors.push(m.text());});
    const level = JSON.parse(fs.readFileSync(path.join(__dirname,'../../levels/burrow.json')));
    level.spawn = [1550,720];
    level.objects = level.objects.filter(o => o.kind !== 'frog' && (mode !== 'unlit' || o.kind !== 'mine_lamp'));
    await page.addInitScript(level => localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(level)),level);
    const url = process.env.NELINKA_URL || 'http://127.0.0.1:8795';
    if(mode === 'minimal') {
      await page.route('**/__trace_minimal',route => route.fulfill({contentType:'text/html',body:`
        <!doctype html><body style="margin:0"><canvas width="2088" height="1305" style="width:100vw;height:100vh"></canvas>
        <script type="module">
        const canvas=document.querySelector('canvas');
        const adapter=await navigator.gpu.requestAdapter();
        const device=await adapter.requestDevice();
        const context=canvas.getContext('webgpu');
        context.configure({device,format:navigator.gpu.getPreferredCanvasFormat(),alphaMode:'opaque'});
        let frame=0;
        function draw() {
          const encoder=device.createCommandEncoder();
          const pass=encoder.beginRenderPass({colorAttachments:[{view:context.getCurrentTexture().createView(),
            clearValue:{r:(frame%240)/240,g:0.2,b:0.3,a:1},loadOp:'clear',storeOp:'store'}]});
          pass.end(); device.queue.submit([encoder.finish()]);
          canvas.dataset.frame=String(++frame); canvas.dataset.ready='true';
          requestAnimationFrame(draw);
        }
        requestAnimationFrame(draw);
        </script>`}));
    }
    await page.goto(mode === 'minimal' ? `${url}/__trace_minimal` : url);
    await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
    await page.locator('canvas').focus();
    if(mode !== 'static' && mode !== 'minimal') await page.keyboard.press('Tab');
    await page.waitForFunction(() => Number(document.querySelector('canvas').dataset.frame)>120);
    const metadata = await page.evaluate(async () => {
      const adapter = await navigator.gpu.requestAdapter();
      return {adapter:{vendor:adapter.info.vendor,architecture:adapter.info.architecture,description:adapter.info.description},
        canvas:[document.querySelector('canvas').width,document.querySelector('canvas').height],devicePixelRatio};
    });
    const cdp = await browser.newBrowserCDPSession();
    const browserVersion = await cdp.send('Browser.getVersion');
    const systemInfo = await cdp.send('SystemInfo.getInfo');
    const {categories} = await cdp.send('Tracing.getCategories');
    const wanted = ['toplevel','blink','blink.user_timing','devtools.timeline','v8','v8.execute','v8.wasm',
      'gpu','gpu.angle','gpu.dawn','viz','cc','benchmark','renderer.scheduler','sequence_manager',
      'disabled-by-default-v8.gc',
      'disabled-by-default-devtools.timeline','disabled-by-default-gpu.service',
      'disabled-by-default-gpu.device','disabled-by-default-gpu.dawn'];
    const includedCategories = wanted.filter(c => categories.includes(c));
    await cdp.send('Tracing.start',{transferMode:'ReturnAsStream',streamFormat:'proto',
      traceConfig:{recordMode:'recordContinuously',traceBufferSizeInKb:262144,includedCategories}});
    const start = await page.evaluate(mode => {
      performance.mark('NELINKA_CAPTURE_BEGIN');
      if(mode==='moving' || mode==='unlit') {
        const canvas=document.querySelector('canvas'); let held;
        window.traceMovement = setInterval(() => {
          if(held) canvas.dispatchEvent(new KeyboardEvent('keyup',{key:held,code:held,bubbles:true}));
          held=held==='ArrowRight'?'ArrowLeft':'ArrowRight';
          canvas.dispatchEvent(new KeyboardEvent('keydown',{key:held,code:held,bubbles:true}));
        },500);
      }
      return {frame:Number(document.querySelector('canvas').dataset.frame),now:performance.now()};
    },mode);
    // No Playwright polling, JS wrappers, or page evaluations during capture.
    await new Promise(resolve => setTimeout(resolve,seconds*1000));
    const end = await page.evaluate(() => {
      performance.mark('NELINKA_CAPTURE_END');
      clearInterval(window.traceMovement);
      return {frame:Number(document.querySelector('canvas').dataset.frame),now:performance.now()};
    });
    const completed = new Promise(resolve => cdp.once('Tracing.tracingComplete',resolve));
    await cdp.send('Tracing.end');
    const {stream,dataLossOccurred} = await completed;
    assert.ok(stream,'Chrome must return the trace stream');
    const fd = fs.openSync(output,'w');
    try {
      for(;;) {
        const chunk = await cdp.send('IO.read',{handle:stream,size:1024*1024});
        fs.writeSync(fd,Buffer.from(chunk.data,chunk.base64Encoded?'base64':'utf8'));
        if(chunk.eof) break;
      }
    } finally {fs.closeSync(fd); await cdp.send('IO.close',{handle:stream});}
    const result = {mode,seconds,output,browser:browser.version(),browserVersion,...metadata,extraArgs,includedCategories,
      start,end,frames:end.frame-start.frame,dataLossOccurred:!!dataLossOccurred,errors};
    fs.writeFileSync(`${output}.system-info.json`,JSON.stringify(systemInfo,null,2));
    fs.writeFileSync(`${output}.json`,JSON.stringify(result,null,2));
    console.log(JSON.stringify(result,null,2));
    assert.equal(!!dataLossOccurred,false,'Trace buffer must not lose events');
    assert.deepEqual(errors,[]);
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
