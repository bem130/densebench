// Browser checks for the locally served gallery. Pass --all with the Windows and reference captures.
import assert from 'node:assert/strict';
import { chromium } from '../size/node_modules/playwright/index.mjs';

const url = process.env.DBDS_GALLERY_URL ?? 'http://127.0.0.1:4185/';
// Headless Shell keeps display-mode: fullscreen after CDP restores the window.
// Use full Chromium in headless mode so both transitions reach the page.
const browser = await chromium.launch(process.env.CHROMIUM_PATH
  ? {executablePath:process.env.CHROMIUM_PATH}
  : {channel:'chromium'});
try {
  const page = await browser.newPage({viewport:{width:1440,height:900},hasTouch:true});
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('response', r => {
    if (r.status() >= 400) errors.push(r.status()+' '+r.url());
  });
  page.setDefaultTimeout(15000);
  await page.goto(url);
  await page.waitForFunction(() => document.querySelector('#status').textContent.includes('画面'));
  const cards = page.locator('figure');
  const n = await cards.count();
  assert(n >= 10);
  if (process.argv.includes('--all')) assert.equal(n,33);
  const shape = await cards.evaluateAll(nodes => nodes.map(node => {
    const c = node.querySelector('canvas,img');
    const buffer = document.createElement('canvas');
    buffer.width = c.naturalWidth || c.width;
    buffer.height = c.naturalHeight || c.height;
    const ctx = buffer.getContext('2d');
    ctx.drawImage(c,0,0);
    const {data} = ctx.getImageData(0,0,buffer.width,buffer.height);
    let nonBlack = 0;
    for (let i=0;i<data.length;i+=4) if (data[i]+data[i+1]+data[i+2]>170) nonBlack++;
    return [buffer.width,buffer.height,nonBlack];
  }));
  const counts = {};
  for (const [w,h,count] of shape) {
    const key = w+'x'+h;
    counts[key] = (counts[key] ?? 0)+1;
    assert(count>1000 && count<w*h);
  }
  assert(counts['800x480']>=10);
  if (process.argv.includes('--all')) {
    assert.deepEqual(counts,{'240x240':2,'320x240':2,'800x480':19,'800x600':2,'1280x720':4,'1920x1080':4});
  }
  assert.equal(await page.locator('.overlap').count(),0);
  await page.locator('h2 button').first().tap();
  const divider = page.locator('#divider');
  await divider.press('ArrowRight');
  assert.equal(await divider.inputValue(),'51');
  const box = await page.locator('.overlap').boundingBox();
  assert(box.y + box.height <= 900);
  await page.mouse.move(box.x+box.width/2,box.y+10);
  await page.mouse.down();
  await page.mouse.move(box.x+box.width/4,box.y+10);
  await page.mouse.up();
  assert.equal(await divider.inputValue(),'25');
  const left = page.locator('#left'), right = page.locator('#right');
  await left.selectOption('scope-canvas.json');
  await right.selectOption('scope-canvas.json');
  assert.equal(await left.inputValue(),'scope-332.bin');
  const session = await page.context().newCDPSession(page);
  const touch = (type,ratio) => session.send('Input.dispatchTouchEvent',{type,
    touchPoints:type==='touchEnd' ? [] : [{x:box.x+box.width*ratio,y:box.y+50}]});
  await touch('touchStart',.25);
  await touch('touchMove',.75);
  await touch('touchEnd',.75);
  assert.equal(await divider.inputValue(),'75');
  await page.waitForURL(/#scope\/332\/web\?cut=75&all=1$/);
  await page.reload();
  await page.locator('.overlap').waitFor();
  assert.equal(await left.inputValue(),'scope-332.bin');
  assert.equal(await right.inputValue(),'scope-canvas.json');
  assert.equal(await divider.inputValue(),'75');
  const diff = page.locator('#difference');
  await diff.click();
  await page.waitForURL(/#scope\/332\/web\?diff=1&cut=75&all=1$/);
  await page.reload();
  await page.locator('.delta').waitFor();
  const changed = await page.locator('.delta').evaluate(el => {
    const [a,b,d] = Array.from(el.children, c => c.getContext('2d').getImageData(0,0,800,480).data);
    let n = 0;
    for (let i=0; i<d.length; i+=4) {
      if (d[i+3] !== 255) throw Error('transparent difference');
      for (let j=0; j<3; j++) {
        if (d[i+j] !== Math.abs(a[i+j]-b[i+j])) throw Error('incorrect difference');
      }
      if (d[i] || d[i+1] || d[i+2]) n++;
    }
    return n;
  });
  assert(changed > 0 && changed < 800*480);
  assert((await page.locator('figure:visible figcaption span').textContent()).includes(changed.toLocaleString('ja')));
  await page.locator('#swap').click();
  assert.equal(await left.inputValue(),'scope-332.bin');
  assert.notEqual(await right.inputValue(),'scope-canvas.json');
  await page.locator('#prev').click();
  assert.equal(await right.inputValue(),'scope-canvas.json');
  await diff.click();
  assert.equal(await page.locator('.delta').count(),0);
  assert.equal(await divider.inputValue(),'75');
  await page.locator('#zoom').selectOption('4');
  await page.locator('.overlap.pan').waitFor();
  await touch('touchStart',.65);
  await touch('touchMove',.55);
  await touch('touchMove',.5);
  await touch('touchEnd',.5);
  await page.waitForFunction(()=>document.querySelector('.overlap').parentElement.scrollLeft>0);
  assert.equal(await divider.inputValue(),'75');
  await page.locator('#zoom').selectOption('0');
  assert.equal(await page.locator('.overlap.pan').count(),0);
  if (process.argv.includes('--all')) {
    await left.selectOption('web-sensor.png');
    assert.match(await page.locator('figure:visible .note').textContent(),/15 秒/);
    await left.selectOption('scope-gpui.png');
    await right.selectOption('scope-egui.png');
    assert.equal(await page.locator('.overlap img').count(),2);
  }
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('figure:visible').count(),n);
  assert.equal(await page.locator('.plane:is(:empty)').count(),0);
  await page.locator('nav button',{hasText:'高頻度'}).click();
  if (await page.locator('#estimate').isVisible()) {
    const metric = page.locator('.metrics:visible b').last();
    assert.match(await metric.textContent(),/余裕 \d+\.\d%/);
    await page.locator('#period').selectOption('1');
    await page.locator('#rebuild').check();
    await page.locator('#cpi').selectOption('4');
    assert.match(await metric.textContent(),/余裕 -/);
    await page.locator('#cpi').selectOption('1');
    await page.locator('#rebuild').uncheck();
    assert.doesNotMatch(await metric.textContent(),/余裕 -/);
  }
  await page.locator('figure:visible canvas').first().tap();
  await page.locator('#zoom').selectOption('4');
  await page.locator('figure:visible .viewport').evaluate(el=>el.scrollTo(340,280));
  await page.locator('figure:visible button').focus();
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.locator('figure:visible b').first().textContent(),'RGB332');
  assert.deepEqual(await page.locator('figure:visible .viewport').evaluate(el=>[el.scrollLeft,el.scrollTop]),[340,280]);
  await page.locator('#zoom').selectOption('0');
  await page.keyboard.press('Escape');
  await page.locator('nav button').first().tap();
  await page.locator('#theme').tap();
  assert.equal(await page.locator('html').getAttribute('class'),'light');
  await page.locator('#theme').tap();
  await page.goto(url+'#imu/332/web?cut=40&zoom=2&period=1&cpi=3&rebuild=1');
  await page.waitForFunction(()=>document.querySelector('#left').value==='imu-332.bin');
  assert.equal(await right.inputValue(),'imu-canvas.json');
  assert.equal(await divider.inputValue(),'40');
  assert.equal(await page.locator('#zoom').inputValue(),'2');
  assert.equal(await page.locator('#cpi').inputValue(),'3');
  assert.equal(await page.locator('#period').inputValue(),'1');
  assert(await page.locator('#rebuild').isChecked());
  await page.goto(url+'#workspace');
  await page.locator('nav [aria-pressed=true]',{hasText:'作業領域'}).waitFor();
  assert.equal(await page.locator('#zoom').inputValue(),'0');
  if(process.argv.includes('--all')) assert.equal(await page.locator('figure:visible').count(),3);
  if (counts['1920x1080']) {
    await page.goto(url+'#fhd/imu111/imu332?diff=1');
    await page.locator('.overlap').waitFor();
    assert.equal(await left.inputValue(),'imu-fhd-111.bin');
    assert.equal(await right.inputValue(),'imu-fhd-332.bin');
    assert.equal(await page.locator('.overlap canvas[width="1920"][height="1080"]:visible').count(),1);
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('figure:visible').count(),4);
    assert(await page.locator('#period').isHidden());
    assert(await page.locator('#rebuild').isHidden());
    await page.goto(url+'#hd');
    await page.locator('figure:visible canvas[width="1280"]').first().waitFor();
    assert.equal(await page.locator('figure:visible').count(),4);
    if (await page.locator('#estimate').isVisible()) {
      const labels = page.locator('figure:visible .metrics span');
      assert.equal(await page.locator('#period').inputValue(),'0');
      assert((await labels.allTextContents()).every(t=>t.includes('30.0 Hz')));
      const spare = page.locator('figure:visible .metrics b').last();
      const at30 = parseFloat((await spare.textContent()).split(' ')[1]);
      await page.locator('#period').selectOption('1');
      assert((await labels.allTextContents()).every(t=>t.includes('60.0 Hz')));
      const at60 = parseFloat((await spare.textContent()).split(' ')[1]);
      assert(Math.abs(2*at30-at60-100)<0.2);
      await page.goto(url+'#timing');
      await page.locator('#timings').waitFor();
      const rows = page.locator('#modeRows tr');
      assert((await rows.count())>=7);
      assert.equal(await page.locator('#warnings').isVisible(),false);
      const record = (await (await page.request.get(url+'resolution.json')).json()).estimates.imu_hd30_332;
      const cells = page.locator('#coreRows tr').last().locator('td');
      assert.equal(await page.locator('#coreComparison').isVisible(),!!record.dual);
      if (record.dual) {
        assert.equal(await page.locator('#coreRows tr').count(),2);
        const free = n => 100*(1-2*n/record.cycles);
        const time = (record.cycles-2*record.dual.handoff_peak)*1e3/record.hz;
        assert.equal(await cells.nth(0).textContent(),free(record.instructions).toFixed(2)+'%');
        assert((await cells.nth(1).textContent()).startsWith(free(record.dual.core0.instructions).toFixed(2)+'%'));
        assert((await cells.nth(2).textContent()).startsWith(free(record.dual.publish).toFixed(2)+'%'));
        assert.equal(await cells.last().textContent(),time.toFixed(2)+' ms');
        await page.locator('#us').fill('100');
        assert.match(await page.locator('#extraLoad').textContent(),/10\.0%.*34 回/);
        assert((await cells.nth(2).textContent()).startsWith((free(record.dual.publish)-10).toFixed(2)+'%'));
        assert.equal(await cells.last().textContent(),(time-3.4).toFixed(2)+' ms');
        assert.equal(new URL(page.url()).hash,'#timing?us=100');
        await page.goto(url+'#timing?rate=300&us=250');
        await page.waitForFunction(()=>document.getElementById('rate').value==='300');
        assert.equal(await cells.last().textContent(),(time-2.5).toFixed(2)+' ms');
        await page.locator('#rate').fill('0');
        assert.equal(await cells.last().textContent(),'—');
        await page.locator('#rate').fill('1000');
        await page.locator('#us').fill('980');
        assert.match(await cells.last().textContent(),/^-.*※/);
        assert(await page.locator('#warnings').isVisible());
        await page.locator('#resetWork').click();
        assert.equal(await cells.last().textContent(),time.toFixed(2)+' ms');
        assert.equal(await page.locator('#warnings').isVisible(),false);
      }
      await page.locator('#cpi').selectOption('4');
      assert(await page.locator('#warnings').isVisible());
      assert.match(await rows.last().innerText(),/※/);
      if (record.dual && record.dual.core0.max_cpi<4) assert.match(await cells.last().textContent(),/描画遅延/);
      await page.locator('#cpi').selectOption('2');
      await page.locator('#modeRows a[href="#hd/imu332?period=1"]').click();
      await page.locator('figure:visible canvas[width="1280"]').waitFor();
      assert.match(await page.locator('figure:visible .metrics span').textContent(),/60.0 Hz/);
      await page.goto(url+'#timing');
      await page.locator('#timings').waitFor();
      await page.setViewportSize({width:390,height:844});
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
      if (record.dual) assert(await cells.last().evaluate(el=>el.getBoundingClientRect().right<=innerWidth));
      const hd = page.locator('#modeRows a[href="#hd/imu332?period=2"]');
      const projected = await hd.textContent();
      assert(await hd.evaluate(el=>el.getBoundingClientRect().right<=innerWidth));
      await hd.tap();
      await page.locator('figure:visible canvas[width="1280"]').waitFor();
      assert.equal(await page.locator('#period').inputValue(),'2');
      assert((await page.locator('figure:visible .metrics b').textContent()).includes(projected));
      await page.setViewportSize({width:1440,height:900});
    }
  }
  if (counts['240x240']) {
    await page.goto(url+'#lcd');
    await page.locator('figure:visible canvas[width="240"]').first().waitFor();
    assert.equal(await page.locator('figure:visible').count(),4);
    assert.equal(await page.locator('#period').isVisible(),false);
    if (await page.locator('#estimate').isVisible()) {
      const label = page.locator('figure:visible .metrics b').last();
      const first = await label.textContent();
      assert.match(first,/推定最小余裕 \d+\.\d%/);
      await page.locator('#cpi').selectOption('4');
      assert.notEqual(await label.textContent(),first);
    }
    await page.goto(url+'#lcd/imu320');
    const lcd = page.locator('figure:visible canvas[width="320"]');
    await lcd.waitFor();
    // Compare all channels with the high-byte-first SPI payload.
    assert(await lcd.evaluate(async c => {
      const bytes = new Uint8Array(await (await fetch('/imu-lcd320-565.bin')).arrayBuffer());
      const pixels = c.getContext('2d').getImageData(0,0,c.width,c.height).data;
      return bytes.length*2 === pixels.length && pixels.every((v,i) => {
        const offset = (i>>>2)*2;
        const raw = (bytes[offset]<<8) | bytes[offset+1];
        return v === [Math.round((raw>>>11)*255/31),Math.round((raw>>>5&63)*255/63),
          Math.round((raw&31)*255/31),255][i%4];
      });
    }));
    await page.locator('h2:visible button').tap();
    assert.equal(await right.inputValue(),'scope-lcd320-565.bin');
    await page.locator('#difference').click();
    assert.equal(await page.locator('.delta canvas[width="320"]').count(),3);
    await page.goto(url+'#lcd/scope240/imu320');
    await page.locator('figure:visible canvas[width="240"]').waitFor();
    assert.equal(await page.locator('.overlap').count(),0);
    await page.setViewportSize({width:390,height:844});
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    await page.setViewportSize({width:1440,height:900});
  }
  await page.goto(url+'#missing/111/332');
  await page.waitForFunction(total=>document.querySelectorAll('figure:not([hidden])').length===total &&
    location.hash==='',n);
  assert.equal(await page.locator('figure:visible').count(),n);
  for (const [width,height] of [[390,844],[320,640],[800,480],[1440,900]]) {
    await page.setViewportSize({width,height});
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    await page.locator('h2 button').first().tap();
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    await page.locator('#separate').tap();
    await page.keyboard.press('Escape');
  }
  if (await page.locator('#workspace').isVisible()) {
    const opened = page.waitForEvent('popup');
    await page.locator('#workspace').click();
    const workspace = await opened;
    await workspace.locator('.dbds-grip').first().waitFor();
    assert.equal(await workspace.locator('.dbds-pane').count(),5);
    await workspace.close();
  }
  // This exercises browser-level fullscreen independently from the page's Fullscreen API.
  const windowPage = await browser.newPage({viewport:null});
  const control = await windowPage.context().newCDPSession(windowPage);
  const {windowId} = await control.send('Browser.getWindowForTarget');
  for (const route of ['', 'workspace.html']) {
    if (route && !(await page.locator('#workspace').isVisible())) continue;
    await windowPage.goto(new URL(route,url).href);
    if (!route) await windowPage.waitForFunction(() => document.querySelector('#status').textContent.includes('画面'));
    for (const state of ['fullscreen','normal']) {
      await control.send('Browser.setWindowBounds',{windowId,bounds:{windowState:state}});
      await windowPage.waitForFunction(full => !document.fullscreenElement &&
        document.getElementById('full').disabled===full &&
        document.getElementById('full').textContent===(full?'F11 で解除':'全画面'),state==='fullscreen',
        {timeout:4000});
    }
  }
  await windowPage.close();
  assert.deepEqual(errors,[]);
  console.log(n+' renderings, links, overlay, pixel differences, keyboard, mouse, touch, zoom, fit, theme and workspace OK');
} finally {
  await browser.close();
}
