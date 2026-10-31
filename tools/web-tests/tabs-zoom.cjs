const {chromium} = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
// Rust f32 fields use different decimal spellings in direct and Value JSON envelopes.
const canonical = value => JSON.parse(JSON.stringify(value, (_, v) => typeof v === 'number' && !Number.isInteger(v) ? Math.fround(v) : v));
(async () => {
  const browser = await chromium.launch({headless:true,args:['--enable-unsafe-swiftshader','--use-gl=angle','--use-angle=swiftshader']});
  try {
    const page = await browser.newPage({viewport:{width:1440,height:978}});
    const errors=[];page.on('pageerror', e=>errors.push(e.message));
    page.on('dialog', d=>d.accept(d.type()==='prompt' ? 'Chapter edited' : undefined));
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:60000});
    const settle = async () => {
      const before=await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(n=>Number(document.querySelector('canvas').dataset.frame)>Number(n)+3,before);
    };
    const press=async chord=>{const keys=chord.split('+');for(const key of keys)await page.keyboard.down(key);await settle();for(const key of keys.reverse())await page.keyboard.up(key);await settle();};
    const snapshot=async()=>{
      const wait=page.waitForEvent('download');await page.locator('#export').click();
      return JSON.parse(await fs.readFile(await (await wait).path(),'utf8'));
    };
    await page.locator('#library-open').click();await page.locator('#builtin-open').click();await page.locator('#library').waitFor({state:'hidden'});
    await page.waitForFunction(()=>document.querySelectorAll('[role=tab]').length===6);
    assert.match(await page.getByRole('tab').nth(1).textContent(), /První tlapky/);
    await page.getByRole('tab').nth(1).click();
    const original=await snapshot();
    await page.locator('#glcanvas').focus();await press('b');
    await page.mouse.move(500,338);await page.mouse.down();await settle();
    await page.mouse.move(650,338,{steps:12});await settle();await page.mouse.up();await settle();
    const edited=await snapshot();assert.equal(edited.surfaces.length,original.surfaces.length+1);
    await page.locator('#glcanvas').focus();await press('Control+s');
    const fork = await page.evaluate(() => JSON.parse(localStorage.getItem('nelinka-workshop-library-v1')));
    assert.equal(fork.campaign.levels.length, 5);
    assert.deepEqual(fork.campaign.levels[0], edited);
    assert.equal(fork.levels.length, 0);
    await page.getByRole('tab').nth(2).click();const second=await snapshot();
    await page.getByRole('tab').nth(1).click();assert.deepEqual(await snapshot(),edited);
    await page.locator('#glcanvas').focus();await press('Control+z');assert.deepEqual(await snapshot(),original);
    await page.getByRole('tab').nth(2).click();assert.deepEqual(await snapshot(),second);
    // Reopening this campaign focuses its existing editors and keeps six tabs.
    await page.locator('#library-open').click();await page.locator('#campaign-open').click();await page.locator('#library').waitFor({state:'hidden'});
    await settle();assert.equal(await page.getByRole('tab').count(),6);
    // The entire edited campaign is immediately exportable and playable.
    await page.locator('#library-open').click();
    const downloadWait = page.waitForEvent('download'); await page.locator('#campaign-export').click();
    const exported = JSON.parse(await fs.readFile(await (await downloadWait).path(), 'utf8'));
    assert.deepEqual(canonical(exported), canonical(fork.campaign));
    const popupWait = page.waitForEvent('popup'); await page.locator('#campaign-play').click();
    const player = await popupWait; await player.locator('canvas[data-ready=true]').waitFor({timeout:60000});
    await player.waitForFunction(() => document.querySelectorAll('#chapters button').length === 5);
    assert.equal(await player.locator('#title').textContent(), 'My Nelinka campaign');
    await player.locator('#chapters button').first().click();
    await player.waitForFunction(() => !document.getElementById('hud').hidden);
    assert.deepEqual(canonical(await player.evaluate(() => JSON.parse(localStorage.getItem('nelinka-custom-progress-v1'))[0])), canonical(fork.campaign));
    await player.close(); await page.locator('#library-close').click();
    await page.mouse.move(700,400);await settle();
    const zoom=async()=>Number(await page.locator('canvas').getAttribute('data-zoom'));
    const initial=await zoom();await page.mouse.wheel(0,100);await settle();
    const out=await zoom();assert.ok(out<initial && out>initial*.8,`${initial} -> ${out}`);
    await page.mouse.wheel(0,-100);await settle();assert.ok(Math.abs(await zoom()-initial)<.005);
    // Line, page and high-resolution pixel events stay bounded and reversible.
    for(const [deltaMode,deltaY] of [[1,1],[2,1],[0,2]]) {
      const before=await zoom();
      await page.locator('canvas').dispatchEvent('wheel',{deltaMode,deltaY,clientX:700,clientY:400,bubbles:true});await settle();
      const after=await zoom();assert.ok(after<before && after>before*.65,`${deltaMode}: ${before} -> ${after}`);
      await page.locator('canvas').dispatchEvent('wheel',{deltaMode,deltaY:-deltaY,clientX:700,clientY:400,bubbles:true});await settle();
    }
    // Chapter edits save back to that chapter, not to the library original.
    const campaign={format:'nelinka-campaign',version:1,name:'Tabs test',levels:[original,second]};
    await page.locator('#file').setInputFiles({name:'campaign.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(campaign))});
    await page.locator('#library[open]').waitFor();await page.locator('#campaign-open').click();
    await page.waitForFunction(()=>document.querySelectorAll('[role=tab]').length===8);
    await page.locator('#save-library').click();await settle();
    await page.waitForFunction(()=>JSON.parse(localStorage.getItem('nelinka-workshop-library-v1')).campaign.levels[1].name==='Chapter edited');
    assert.equal(await page.evaluate(()=>JSON.parse(localStorage.getItem('nelinka-workshop-library-v1')).levels.length),0);
    await page.screenshot({path:'/tmp/nelinka-tabs.png'});
    assert.deepEqual(errors,[]);
    console.log('PASS: complete built-in campaign customization, chapter save, full campaign export/play, independent tabs and undo, gradual zoom');
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
