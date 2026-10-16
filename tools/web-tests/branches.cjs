const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const key='nelinka-workshop-level-v2';
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:944}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text()))errors.push(m.text());});
  await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const f=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,f);};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(k=>JSON.parse(localStorage.getItem(k)),key);};
  const screen=p=>[(p[0]-250)*1.4+832,(p[1]-368)*1.4+476+44];
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  await page.locator('canvas').focus();
  const base=await save();
  const draw=async(a,b,preview=false)=>{
   await press('p');await page.mouse.move(...screen(a));await page.mouse.down();await settle();
   await page.mouse.move(...screen(b),{steps:12});await settle();
   if(preview) {
    await page.screenshot({path:path.join(shots,'branch-drag-preview.png')});
    // Save cancels a canvas draw gesture, and must not persist its preview.
    assert.deepEqual(await save(),base,'branch preview must not enter the document');
    await page.mouse.up();await settle();
    return draw(a,b);
   }
   await page.mouse.up();await settle();return save();
  };
  const first=await draw([96,304],[304,208],true);
  const branch=first.surfaces.at(-1);
  assert.deepEqual(branch.a,[96,304]);assert.deepEqual(branch.b,[304,208]);
  assert.equal(branch.depth,24);assert.equal(branch.one_way,true);
  // A near-endpoint gesture must join exactly, even drawing back to the left.
  const fork=await draw([301,210],[176,112]);
  assert.deepEqual(fork.surfaces.at(-1).b,branch.b);
  assert.deepEqual(fork.surfaces.at(-1).a,[176,112]);
  await press('Control+z');assert.deepEqual(await save(),first);
  await press('Control+z');assert.deepEqual(await save(),base);
  await press('Control+Shift+z');assert.deepEqual(await save(),first);
  // Render a forked tree fixture without changing any checked-in level.
  const tree={...base,name:'Branch playground',treats:[],objects:[],surfaces:[
   {id:1,a:[-256,448],b:[768,448],depth:500,material:'grass',one_way:false},
   ...[
    [[120,448],[224,288],52],[[224,288],[320,160],30],
    [[24,256],[224,288],28],[[224,288],[496,240],28],
    [[320,160],[448,96],18],[[176,112],[320,160],20],
    [[496,240],[608,160],18],
   ].map(([a,b,depth],i)=>({id:i+2,a,b,depth,material:'wood',one_way:true}))
  ]};
  await page.evaluate(({key,tree})=>localStorage.setItem(key,JSON.stringify(tree)),{key,tree});
  await page.reload();await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});await settle();
  await page.mouse.move(80,60);await settle();
  await page.screenshot({path:path.join(shots,'branch-playground.png')});
  assert.deepEqual(errors,[]);
  console.log('PASS: angled branch gesture, fork endpoint snapping, live-preview isolation, single-step undo/redo, forked-tree render');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
