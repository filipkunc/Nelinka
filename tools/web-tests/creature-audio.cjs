const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978}}),errors=[];
  await require('./audio-probe.cjs')(page);
  page.on('pageerror',e=>errors.push(e.message));
  const fixture=require('../../old_levels/meadow.json');
  fixture.version=8;
  fixture.objects=['bee','hedgehog','frog'].map((kind,i)=>({id:100+i,kind,position:[300,448],size:[40,29],travel:[30,0],period:2,speed:kind==='hedgehog'?25:0,text:''}));
  fixture.objects.push({id:103,kind:'waterfall',position:[450,160],size:[96,288],travel:[0,0],period:2,speed:0,text:''});
  await page.addInitScript(level=>localStorage.setItem('nelinka-workshop-level-v2',JSON.stringify(level)),fixture);
  await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
  const canvasTop=(await page.locator('canvas').boundingBox()).y;
  await page.locator('canvas').click({position:{x:800,y:200}});
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+3,f);};
  const press=async key=>{await page.keyboard.down(key);await settle();await page.keyboard.up(key);await settle();};
  assert.equal(await page.evaluate(()=>audioPlays.length),0);
  await press('Tab');
  await page.waitForFunction(()=>[1.35,0.72,0.86,0.36].every(duration=>audioPlays.filter(s=>Math.abs(s.duration-duration)<0.01).length>=2),null,{timeout:30000});
  const plays=await page.evaluate(()=>audioPlays);
  for(const duration of [1.35,0.72,0.86,0.36]) {
   const calls=plays.filter(s=>Math.abs(s.duration-duration)<0.01);
   assert.ok(calls.length>=2,`repeated wildlife voice ${duration}: ${JSON.stringify(plays)}`);
   assert.ok(calls.every(s=>s.peak>0 && s.peak<1 && s.state==='running'));
   for(let i=1;i<calls.length;i++) assert.notEqual(calls[i].signature,calls[i-1].signature,'no immediate variant repeats');
  }
  const water=plays.filter(s=>s.looped);
  assert.equal(water.length,1,'waterfall starts one continuous loop');
  assert.ok(Math.abs(water[0].duration-5.8)<0.01 && water[0].peak>0 && water[0].peak<1);
  assert.equal(await page.evaluate(()=>audioActiveLoops.size),1);
  await page.mouse.click(1310,canvasTop+63);await page.waitForTimeout(200);
  assert.equal(await page.evaluate(()=>audioActiveLoops.size),0,'mute stops the water loop');
  await page.evaluate(()=>audioPlays.length=0);await page.waitForTimeout(2500);
  assert.equal(await page.evaluate(()=>audioPlays.length),0,'mute suppresses wildlife');
  await page.mouse.click(1310,canvasTop+63);await page.waitForTimeout(3500);
  assert.ok(await page.evaluate(()=>audioPlays.length)>0,'wildlife resumes after unmute');
  assert.equal(await page.evaluate(()=>audioActiveLoops.size),1,'water loop resumes once');
  await press('Tab');await page.evaluate(()=>audioPlays.length=0);await page.waitForTimeout(2000);
  assert.equal(await page.evaluate(()=>audioPlays.length),0,'editor stays silent');
  assert.equal(await page.evaluate(()=>audioActiveLoops.size),0,'leaving playtest stops water');
  assert.deepEqual(errors,[]);
  console.log('PASS: all wildlife voices decoded, unlocked, varied, muted and stopped on leaving playtest');
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
