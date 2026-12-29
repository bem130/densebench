// Capture only the workspace example and, if supplied, the local sensor viewer's demo.
import { chromium } from '../size/node_modules/playwright/index.mjs';
import { copyFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const dir = new URL('../../target/gallery/', import.meta.url);
mkdirSync(dir,{recursive:true});
const workspace = new URL('workspace.html',dir);
copyFileSync(new URL('../size/out/workspace.html',import.meta.url),workspace);
copyFileSync(new URL('../../web/dist/paint.js',import.meta.url),new URL('paint.js',dir));
const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH});
try {
  const page = await browser.newPage({viewport:{width:800,height:480},hasTouch:true});
  page.setDefaultTimeout(6000);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  async function capture(file) {
    await page.evaluate(async()=>{
      await document.fonts.ready;
      await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
    });
    if (errors.length) throw Error(errors.join('\n'));
    await page.screenshot({path:fileURLToPath(new URL(file, dir))});
  }
  await page.goto(workspace.href);
  await page.locator('.dbds-grip').first().waitFor();
  await capture('web.png');
  if (process.env.SENSOR_VIEWER) {
    await page.goto(pathToFileURL(resolve(process.env.SENSOR_VIEWER)).href);
    await page.locator('#demo').click();
    await page.locator('figure:not([hidden]) .plot canvas').first().waitFor();
    await capture('web-sensor.png');
  }
} finally {
  await browser.close();
}
