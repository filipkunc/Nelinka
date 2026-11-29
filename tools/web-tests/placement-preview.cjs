const {chromium}=require('@playwright/test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const key='nelinka-workshop-level-v2';
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
 try {
  const page=await browser.newPage({viewport:{width:1440,height:978}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text()))errors.push(m.text());});
  await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
  await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
  const settle=async()=>{const frame=await page.locator('canvas').getAttribute('data-frame');await page.waitForFunction(f=>+document.querySelector('canvas').dataset.frame>=+f+2,frame);};
  const canvasTop=(await page.locator('canvas').boundingBox()).y;
  const click=async(x,y)=>{await page.mouse.click(x,y+canvasTop);await settle();};
  const press=async chord=>{const keys=chord.split('+');for(const k of keys)await page.keyboard.down(k);await settle();for(const k of keys.reverse())await page.keyboard.up(k);await settle();};
  const save=async()=>{await press('Control+s');return page.evaluate(k=>JSON.parse(localStorage.getItem(k)),key);};
  const ui=require('./editor-ui.cjs')(page,click,press,settle);
  const base=await save();
  const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
  for(const [zoom,snap] of [[1.4,true],[2.5,true],[2.5,false]]) {
   if(zoom===2.5 && snap) {
    await page.mouse.move(832,canvasTop+476);
    for(let i=0;i<2;i++){await page.mouse.wheel(0,-300);await settle();}
    assert.equal(Number(await page.locator('canvas').getAttribute('data-zoom')),zoom);
   }
   if(!snap) await press('n');
   for(const name of ['Moving log','Wood','Hanging vines']) {
    await ui.search(name);
    await page.mouse.move(110,canvasTop+250);await page.mouse.down();await settle();
    await page.mouse.move(803,canvasTop+257,{steps:12});await settle();
    // A live preview must never enter Save or consume an authored object ID.
    assert.deepEqual(await save(),base);
    const world=[(803-832)/zoom+250,(257-476)/zoom+368].map(v=>snap?Math.round(v/16)*16:v);
    const anchor=[(world[0]-250)*zoom+832,(world[1]-368)*zoom+476];
    // Sample artwork away from selection handles, including the vine's seeded
    // leaf pattern above the animated ground plants. A thumbnail-sized or
    // differently seeded ghost cannot match.
    const clip=name==='Hanging vines'
      ? {x:Math.ceil(anchor[0]-28*zoom),y:Math.ceil(anchor[1]+canvasTop+35*zoom),width:Math.floor(56*zoom),height:Math.floor(60*zoom)}
      : {x:Math.ceil(anchor[0]+(name==='Wood'?12:-60)*zoom),y:Math.ceil(anchor[1]+canvasTop+9*zoom),width:Math.floor((name==='Wood'?100:120)*zoom),height:Math.floor(9*zoom)};
    const preview=await page.screenshot({clip});
    await page.screenshot({path:path.join(shots,`placement-preview-${name.replaceAll(' ','-')}-${zoom}-${snap}.png`)});
    await page.mouse.up();await settle();
    const placed=await save();
    const position=name==='Wood'?placed.surfaces.at(-1).a:placed.objects.at(-1).position;
    assert.ok(position.every((v,i)=>Math.abs(v-world[i])<0.001),`${name} must drop at ${world}, got ${position}`);
    if(name==='Wood') {
     assert.equal(placed.surfaces.at(-1).material,'wood');
     assert.equal(placed.surfaces.length,base.surfaces.length+1);
    } else {
     assert.equal(placed.objects.at(-1).kind,name==='Moving log'?'moving_log':'hanging_vines');
     assert.equal(placed.objects.length,base.objects.length+1);
    }
    await click(600,150); // Remove selection overlays before comparing artwork.
    assert.ok((await page.screenshot({clip})).equals(preview),`${name} preview must match the dropped artwork at zoom ${zoom}, snap ${snap}`);
    await press('Control+z');assert.deepEqual(await save(),base);
   }
  }
  assert.deepEqual(errors,[]);
  console.log('PASS: full-size object/terrain previews match dropped pixels at two zooms, snapping on/off, preview Save isolation and one-step undo');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
