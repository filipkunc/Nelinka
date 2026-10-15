// Compare material density on thin/deep slopes and review the thickness handle.
const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const key = 'nelinka-workshop-level-v2';
(async () => {
  const shots = path.resolve(__dirname, '../../screenshots');
  fs.mkdirSync(shots, {recursive:true});
  const browser = await chromium.launch({headless:true, args:[
    '--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'
  ]});
  try {
    const page = await browser.newPage({viewport:{width:1440,height:944}});
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (m.type()==='error' || /PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text())) errors.push(m.text());
    });
    const level = {version:2,name:'Texture density / thickness handles',spawn:[150,448],exit:[620,570],treats:[],surfaces:[
      {id:0,a:[-100,570],b:[620,570],depth:300,material:'grass',one_way:false},
      {id:1,a:[30,200],b:[470,130],depth:24,material:'wood',one_way:true},
      {id:2,a:[30,350],b:[470,280],depth:140,material:'wood',one_way:true},
    ]};
    await page.addInitScript(({key,level}) => localStorage.setItem(key,JSON.stringify(level)), {key,level});
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await page.locator('canvas[data-ready=true]').waitFor({timeout:30000});
    const settle = async () => {
      const frame = await page.locator('canvas').getAttribute('data-frame');
      await page.waitForFunction(before => Number(document.querySelector('canvas').dataset.frame) >= Number(before) + 2, frame);
    };
    const screen = p => [(p[0]-250)*1.4+720,(p[1]-368)*1.4+476+44];
    await page.locator('canvas').focus();
    await page.keyboard.press('g',{delay:60});
    await page.mouse.click(...screen([350,370])); await settle();
    await page.screenshot({path:path.join(shots,'terrain-handles.png')});
    await page.mouse.move(...screen([250,455])); await page.mouse.down(); await settle();
    await page.mouse.move(...screen([250,535]),{steps:12}); await settle();
    await page.mouse.up(); await settle();
    await page.keyboard.press('Control+s',{delay:60}); await settle();
    const resized = await page.evaluate(key => JSON.parse(localStorage.getItem(key)),key);
    assert.deepEqual(resized.surfaces[2].a,level.surfaces[2].a);
    assert.deepEqual(resized.surfaces[2].b,level.surfaces[2].b);
    assert.equal(resized.surfaces[2].depth,220);
    await page.screenshot({path:path.join(shots,'terrain-resized.png')});
    assert.deepEqual(errors,[]);
    console.log('PASS: thin/deep sloping wood at consistent scale, square thickness handle; screenshots/terrain-{handles,resized}.png');
  } finally { await browser.close(); }
})().catch(e => {console.error(e);process.exitCode=1;});
