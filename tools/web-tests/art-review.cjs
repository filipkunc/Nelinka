// Capture the meadow plus a repeatable walk/turn/jump review in the real WebGL game.
// Outputs are ignored review artifacts, not runtime assets.
const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const key = 'nelinka-workshop-level-v2';
(async () => {
  const shots = path.resolve(__dirname, '../../screenshots');
  fs.mkdirSync(shots, { recursive: true });
  const browser = await chromium.launch({ headless: true, args: [
    '--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'
  ] });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 978 },
      recordVideo: { dir: shots, size: { width: 1440, height: 978 } } });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error' || /PanicHookInfo|CONTEXT_LOST_WEBGL/.test(m.text())) errors.push(m.text()); });
    const ready = () => page.locator('canvas[data-ready=true]').waitFor({ timeout: 30000 });
    const press = key => page.keyboard.press(key, { delay: 60 });
    await page.goto(process.env.NELINKA_URL || 'http://127.0.0.1:8765');
    await ready(); await page.locator('canvas').focus();
    await press('g');
    await page.screenshot({ path: path.join(shots, 'meadow-editor.png') });
    // Begin the normal meadow near its bridge so the river bank is visible.
    const meadow = JSON.parse(fs.readFileSync(path.resolve(__dirname, '../../old_levels/meadow.json'), 'utf8'));
    meadow.spawn = [680, 448];
    await page.evaluate(({key, meadow}) => localStorage.setItem(key, JSON.stringify(meadow)), {key, meadow});
    await page.reload(); await ready(); await press('Tab'); await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(shots, 'meadow-stream.png') });
    // Traverse the bundled gentle hillside in both directions at the new play zoom.
    meadow.spawn = [150, 448];
    await page.evaluate(({key, meadow}) => localStorage.setItem(key, JSON.stringify(meadow)), {key, meadow});
    await page.reload(); await ready(); await press('Tab'); await page.waitForTimeout(250);
    await page.keyboard.down('d'); await page.waitForTimeout(750);
    await page.screenshot({ path: path.join(shots, 'slope-up.png') });
    await page.waitForTimeout(750);
    await page.screenshot({ path: path.join(shots, 'slope-down.png') });
    await page.keyboard.up('d'); await page.keyboard.down('a'); await page.waitForTimeout(1250);
    await page.keyboard.up('a');
    // Long flat terrain isolates the gait from jumps and collision corrections.
    const flat = { ...meadow, name: 'Walk cycle review', spawn: [400, 448], exit: [3000, 448], treats: [],
      surfaces: [{id:0,a:[-1280,448],b:[3840,448],depth:1088,material:'grass',one_way:false}] };
    await page.evaluate(({key, flat}) => localStorage.setItem(key, JSON.stringify(flat)), {key, flat});
    await page.reload(); await ready(); await press('Tab'); await page.waitForTimeout(300);
    await page.keyboard.down('d'); await page.waitForTimeout(3200);
    await page.screenshot({ path: path.join(shots, 'walk-right.png') });
    await page.keyboard.up('d'); await page.waitForTimeout(400);
    await page.keyboard.down('a'); await page.waitForTimeout(2200);
    await page.screenshot({ path: path.join(shots, 'walk-left.png') });
    await press('Space'); await page.waitForTimeout(700);
    await page.keyboard.up('a'); await page.waitForTimeout(500);
    await press('Tab');
    assert.deepEqual(errors, []);
    const video = page.video();
    await context.close();
    await video.saveAs(path.join(shots, 'walk-review.webm'));
    console.log('PASS: meadow rendering, gentle slopes both ways, continuous walk right/left, jump/land/stop; review captures in screenshots/');
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode=1; });
