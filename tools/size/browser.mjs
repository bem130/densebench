// Exercise the measured assets without a development server or external requests.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const out = new URL('./out/', import.meta.url);
const variants = JSON.parse(readFileSync(new URL('sizes.json', out), 'utf8'));
const browser = await chromium.launch({executablePath: process.env.CHROMIUM_PATH});
try {
  for (const name of Object.keys(variants)) {
    const page = await browser.newPage({hasTouch: true});
    const errors = [];
    page.on('pageerror', error => errors.push(error));
    page.setDefaultTimeout(4000);
    await page.route('https://bench.test/**', route => {
      const path = new URL(route.request().url()).pathname.slice(1);
      return route.fulfill({path: fileURLToPath(new URL(path, out))});
    });
    await page.goto('https://bench.test/' + name + '/index.html');
    const field = page.getByRole('spinbutton');
    const rail = page.getByRole('slider');
    const up = page.getByRole('button', {name: '幅を増やす'});
    const down = page.getByRole('button', {name: '幅を減らす'});
    assert.equal(await field.inputValue(), '50', name);
    await up.click();
    assert.equal(await field.inputValue(), '51', name);
    await down.tap();
    assert.equal(await field.inputValue(), '50', name);
    await field.fill('99');
    await field.press('Enter');
    await rail.press('ArrowRight');
    assert.equal(await field.inputValue(), '100', name);
    assert(await up.isDisabled(), name);
    await rail.press('Home');
    assert.equal(await field.inputValue(), '1', name);
    assert(await down.isDisabled(), name);
    await field.fill('88');
    await field.press('Escape');
    assert.equal(await field.inputValue(), '1', name);
    await field.fill('101');
    await field.press('Enter');
    assert.equal(await field.inputValue(), '1', name);
    assert.deepEqual(errors, [], name);
    console.log(name, 'OK');
    await page.close();
  }
  const demo = await browser.newPage({hasTouch: true, viewport: {width: 360, height: 600}});
  const web = new URL('../../web/', import.meta.url);
  await demo.route('https://demo.test/**', route => {
    const path = new URL(route.request().url()).pathname.slice(1);
    return route.fulfill({path: fileURLToPath(new URL(path, web))});
  });
  await demo.goto('https://demo.test/example.html');
  const rail = demo.getByRole('slider');
  const field = demo.getByRole('spinbutton');
  await demo.getByRole('combobox').selectOption('log');
  assert.equal(await field.inputValue(), '10');
  assert.equal(await rail.inputValue(), '0.5');
  await rail.press('ArrowRight');
  assert.equal(await field.inputValue(), '11');
  await demo.getByRole('combobox').selectOption('linear');
  assert.equal(await field.inputValue(), '11');
  await rail.tap();
  assert(Math.abs(Number(await field.inputValue()) - 51) <= 2);
  await demo.getByRole('checkbox').check();
  assert.equal(await demo.locator('html').getAttribute('data-theme'), 'light');
  assert(await demo.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  console.log('example OK');
} finally {
  await browser.close();
}
