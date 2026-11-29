const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const key = 'nelinka-workshop-level-v2';

(async () => {
  const browser = await chromium.launch({ headless: true, args: [
    '--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'
  ] });
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 978 } });
    if (process.env.NELINKA_CPU_RATE) {
      const session = await page.context().newCDPSession(page);
      await session.send('Emulation.setCPUThrottlingRate', {rate:Number(process.env.NELINKA_CPU_RATE)});
    }
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', message => {
      if (message.type() === 'error' || /PanicHookInfo|CONTEXT_LOST_WEBGL/.test(message.text())) errors.push(message.text());
    });
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
    const settle = async () => {
      const frame = await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(before => Number(document.querySelector('canvas').dataset.frame) >= Number(before) + 2, frame);
    };
    const press = async chord => {
      const keys = chord.split('+');
      for (const key of keys) await page.keyboard.down(key);
      await settle();
      for (const key of keys.reverse()) await page.keyboard.up(key);
      await settle();
    };
    const click = async (x,y) => { await page.mouse.click(x,y+78); await settle(); };
    const save = async () => {
      await press('Control+s');
      return page.evaluate(key => JSON.parse(localStorage.getItem(key)), key);
    };
    const drag = async (a,b) => {
      await page.mouse.move(a[0],a[1]+78);await page.mouse.down();await settle();
      await page.mouse.move(b[0],b[1]+78,{steps:12});await settle();
      await page.mouse.up();await settle();
    };
    const ui = require('./editor-ui.cjs')(page, click, press, settle);
    await page.locator('#glcanvas').focus();await settle();
    await click(1395,62); // Open the inspector for geometry/property checks.
    const original = await save(); assert.equal(original.version,10);

    // A dragged block is one editable surface and one undo transaction.
    await press('b'); await drag([500,260],[630,260]);
    const painted=await save();
    if(painted.surfaces.length!==original.surfaces.length+1) {
      fs.mkdirSync(path.resolve(__dirname,'../../screenshots'),{recursive:true});
      await page.screenshot({path:path.resolve(__dirname,'../../screenshots/paint-failure.png')});
    }
    assert.equal(painted.surfaces.length,original.surfaces.length+1);
    await press('Control+z');assert.deepEqual(await save(),original);
    await press('Control+Shift+z');assert.deepEqual(await save(),painted);

    await press('Control+z');assert.deepEqual(await save(),original);

    // Draw, select and reshape a freeform platform using its endpoint handle.
    await press('p');await drag([760,230],[920,195]);
    let shaped=await save();assert.equal(shaped.surfaces.length,original.surfaces.length+1);
    const created=shaped.surfaces.at(-1);
    const worldToScreen=p=>[(p[0]-250)*1.4+720,(p[1]-368)*1.4+476];
    // Placement switches to Select: the body and endpoints work immediately.
    const middle=p=>worldToScreen([(p.a[0]+p.b[0])/2,(p.a[1]+p.b[1])/2+p.depth/2]);
    const body=middle(created);
    await drag(body,[body[0]+56,body[1]+28]);
    const moved=(await save()).surfaces.at(-1);
    assert.notDeepEqual(moved.a,created.a,'new platform should drag without manually switching tools');
    assert.deepEqual(moved.b.map((v,i)=>v-created.b[i]),moved.a.map((v,i)=>v-created.a[i]));
    await press('Control+z');assert.deepEqual((await save()).surfaces.at(-1),created);
    await press('v');const endpoint=worldToScreen(created.b);
    await drag(endpoint,[endpoint[0],endpoint[1]+30]);
    shaped=await save();assert.notEqual(shaped.surfaces.at(-1).b[1],created.b[1]);
    const edited=shaped.surfaces.at(-1);
    // The third handle changes thickness without translating or re-angling the top.
    const thickness=worldToScreen([(edited.a[0]+edited.b[0])/2,(edited.a[1]+edited.b[1])/2+edited.depth]);
    await drag(thickness,[thickness[0],thickness[1]+112]);
    const thick=(await save()).surfaces.at(-1);
    assert.ok(thick.depth>edited.depth);assert.deepEqual(thick.a,edited.a);assert.deepEqual(thick.b,edited.b);
    await press('Control+z');assert.deepEqual(await save(),shaped);
    await press('Control+Shift+z');assert.equal((await save()).surfaces.at(-1).depth,thick.depth);
    await press('Control+z');await click(...middle(edited));
    await press('Delete');assert.equal((await save()).surfaces.length,original.surfaces.length);
    await press('Control+z');assert.deepEqual(await save(),shaped);
    await press('Control+Shift+z');assert.equal((await save()).surfaces.length,original.surfaces.length);
    await press('Control+z');assert.deepEqual(await save(),shaped);
    // Eraser removes objects; right-click opens a non-destructive command menu.
    await press('e');await click(...middle(edited));
    let erased=await save();assert.equal(erased.surfaces.length,original.surfaces.length);assert.deepEqual(erased.surfaces,shaped.surfaces.filter(s=>s.id!==edited.id));
    await press('Control+z');assert.deepEqual(await save(),shaped);
    await press('v');const m=middle(edited);
    await page.mouse.click(m[0],m[1]+78,{button:'right'});await settle();
    await press('Escape');assert.deepEqual(await save(),shaped);
    // Select an existing body and use its inspector to edit and delete it.
    await click(...middle(edited));await click(1275,190);await click(1260,239);
    assert.notEqual((await save()).surfaces.at(-1).material,edited.material);
    await press('Control+z');await click(...middle(edited));
    // Collision is explicit, persists in the document, and is undoable.
    await click(1275,238);await click(1260,263);
    assert.equal((await save()).surfaces.at(-1).one_way,false);
    await press('Control+z');
    assert.equal((await save()).surfaces.at(-1).one_way,true);
    await click(...middle(edited));
    await click(1335,432);assert.equal((await save()).surfaces.length,original.surfaces.length);
    await press('Control+z');assert.deepEqual(await save(),shaped);
    // The default slope brush creates a 2:1 solid grass ramp using editable endpoints.
    await ui.choose('Ramp up');await click(1040,270);
    const ramp=(await save()).surfaces.at(-1);
    assert.equal((ramp.b[1]-ramp.a[1])/(ramp.b[0]-ramp.a[0]),-0.5);
    assert.equal(ramp.material,'grass');assert.equal(ramp.one_way,false);
    await press('Control+z');assert.deepEqual(await save(),shaped);
    const beforePlay=shaped;
    await press('Tab');await page.keyboard.down('d');await page.keyboard.down('Space');
    await page.waitForTimeout(700);await page.keyboard.up('Space');await page.keyboard.up('d');
    await page.mouse.move(900,400);await page.mouse.wheel(0,-100);await settle();
    const shots=path.resolve(__dirname,'../../screenshots');fs.mkdirSync(shots,{recursive:true});
    await page.screenshot({path:path.join(shots,'playtest.png')});
    await ui.play(); // Stop must not draw controls from the destroyed playtest.
    assert.deepEqual(errors,[],'Stop must finish its frame without a Rust panic');
    assert.deepEqual(await save(),beforePlay);
    // Undo still refers to the endpoint edit from before the playtest.
    await press('Control+z');assert.deepEqual((await save()).surfaces.at(-1).b,created.b);
    await press('Control+Shift+z');assert.deepEqual(await save(),beforePlay);
    await page.screenshot({path:path.join(shots,'editor.png')});

    // Reload preserves the saved document; malformed input cannot replace it.
    await page.reload();await page.locator('canvas[data-ready=true]').waitFor();await settle();
    assert.deepEqual(await save(),beforePlay);
    await page.evaluate(key=>localStorage.setItem(key,'{"version":99}'),key);
    await ui.load(); // Load
    assert.deepEqual(await save(),beforePlay);
    // Complete a real, tiny level, then exercise the same toolbar transition.
    const finishedLevel=structuredClone(original);
    finishedLevel.exit=[...finishedLevel.spawn];
    finishedLevel.treats=[{id:100,position:[finishedLevel.spawn[0],finishedLevel.spawn[1]-22]}];
    await page.evaluate(({key,level})=>localStorage.setItem(key,JSON.stringify(level)),{key,level:finishedLevel});
    await ui.load(); // Load the finish-line fixture.
    await ui.play(); // Play via the toolbar.
    await page.waitForTimeout(500);
    await page.screenshot({path:path.join(shots,'completed-level.png')});
    await ui.play(); // Stop after completion.
    assert.deepEqual(await save(),finishedLevel);
    await press('b');await click(1000,200);
    assert.ok((await save()).surfaces.length>finishedLevel.surfaces.length,'editor must still accept edits after stopping');
    assert.deepEqual(errors,[]);
    console.log('PASS: unified terrain shapes, undo/redo, body/endpoints/thickness handles, Delete/eraser/right-click/inspector, gentle ramps, isolated playtest, persistence, invalid load, toolbar Stop before/after completion, WebGL rendering');
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode=1; });
