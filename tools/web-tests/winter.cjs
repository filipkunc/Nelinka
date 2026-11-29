const { chromium } = require('@playwright/test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

(async () => {
  const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'] });
  try {
    const root = process.env.NELINKA_URL || 'http://127.0.0.1:8765';
    const page = await browser.newPage({ viewport: { width: 1440, height: 978 } });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    const ready = () => page.locator('canvas[data-ready=true]').waitFor({ timeout: 60000 });
    const settle = async () => {
      const frame = Number(await page.locator('canvas').getAttribute('data-frame'));
      await page.waitForFunction(f => Number(document.querySelector('canvas').dataset.frame) >= f + 2, frame);
    };
    const click = async (x, y) => { await page.mouse.click(x, y + 78); await settle(); };
    const press = async chord => {
      const keys = chord.split('+');
      for (const key of keys) await page.keyboard.down(key);
      await settle();
      for (const key of keys.reverse()) await page.keyboard.up(key);
      await settle();
    };
    const save = async () => {
      await press('Control+s');
      return page.evaluate(() => JSON.parse(localStorage.getItem('nelinka-workshop-level-v2')));
    };
    const ui = require('./editor-ui.cjs')(page, click, press, settle);
    const propThumbnails = async () => {
      const thumbnail = row => page.screenshot({ clip: { x: 18, y: 302 + row * 76, width: 68, height: 54 } });
      await ui.search('stone');
      const sinking = await thumbnail(0);
      const fixed = await thumbnail(1);
      await ui.search('Moving log');
      return [sinking, fixed, await thumbnail(0)];
    };
    await page.goto(root);
    await ready();
    const meadowProps = await propThumbnails();
    await click(348, 15); await click(400, 103);
    const winter = JSON.parse(fs.readFileSync(path.join(__dirname, '../../levels/stopy-ve-snehu.json')));
    assert.deepEqual(await save(), winter);
    const winterProps = await propThumbnails();
    for (const [i, name] of ['sinking stone', 'stone', 'moving log'].entries()) {
      assert.ok(!winterProps[i].equals(meadowProps[i]), name + ' should show its winter artwork in the palette');
    }
    await ui.clearSearch();
    await press('Tab'); await press('ArrowRight'); await press('Tab');
    assert.deepEqual(await save(), winter);

    // Run the saved workshop document in the player to observe the actual HUD
    // rescue count and finish screen with normal directional input.
    await page.evaluate(level => sessionStorage.setItem('nelinka-custom-play', JSON.stringify({
      format: 'nelinka-campaign', version: 1, name: level.name, levels: [level]
    })), winter);
    await page.goto(new URL('player.html?custom=1', root).href);
    await ready();
    await page.locator('#chapters button').filter({ hasText: winter.name }).click();
    const stats = page.locator('#stats');
    await stats.filter({ hasText: 'Kachňátka 0/1' }).waitFor();
    const shots = path.join(__dirname, '../../screenshots');
    fs.mkdirSync(shots, { recursive: true });
    await page.keyboard.down('ArrowRight');
    await page.waitForTimeout(1400);
    await page.screenshot({ path: path.join(shots, 'winter-fork.png') });
    await stats.filter({ hasText: 'Kachňátka 1/1' }).waitFor({ timeout: 60000 });
    await page.keyboard.up('ArrowRight');
    await page.screenshot({ path: path.join(shots, 'winter-rescue.png') });
    await page.keyboard.down('ArrowLeft');
    await page.locator('#title').filter({ hasText: 'Všichni jsou doma!' }).waitFor({ timeout: 60000 });
    await page.keyboard.up('ArrowLeft');
    assert.deepEqual(errors, []);
    console.log('PASS: winter workshop example, isolated playtest, marked lower route, duckling rescue and return home');
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
