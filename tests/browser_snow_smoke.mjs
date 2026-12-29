// Browser smoke test for snow load.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_snow_smoke_test()` on the wasm module. That export runs the
// same Rust smoke report as the desktop proof: snow weight is zero in summer
// and at season amount 0, winter snow droops the crown and thins the outer
// leaves, the software preview differs, and the GLB extras and OBJ comment
// carry the weight.
//
// Run with: node tests/browser_snow_smoke.mjs [url]
// If no URL is given the script serves ./dist-web on a free local port.
// Needs the `playwright` package (`npm install playwright` and
// `npx playwright install chromium`).

import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const webDir = process.env.GROVE_WEB_DIR || path.join(root, 'dist-web');

const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.css': 'text/css',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};

function serve(dir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((request, response) => {
      const url = new URL(request.url, 'http://127.0.0.1');
      let file = path.normalize(path.join(dir, decodeURIComponent(url.pathname)));
      if (!file.startsWith(dir)) {
        response.writeHead(403).end();
        return;
      }
      if (fs.existsSync(file) && fs.statSync(file).isDirectory()) {
        file = path.join(file, 'index.html');
      }
      if (!fs.existsSync(file)) {
        response.writeHead(404).end('not found');
        return;
      }
      response.writeHead(200, { 'content-type': types[path.extname(file)] || 'application/octet-stream' });
      fs.createReadStream(file).pipe(response);
    });
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      resolve({ server, url: `http://127.0.0.1:${address.port}/` });
    });
  });
}

function check(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

async function waitForBoot(page) {
  await page.waitForFunction(() => !document.getElementById('grove-loading'), null, {
    timeout: 120000,
  });
}

async function main() {
  let chromium;
  try {
    ({ chromium } = await import('playwright'));
  } catch (error) {
    throw new Error(
      'This smoke test needs Playwright. Install it with: npm install playwright && npx playwright install chromium',
    );
  }
  let owned = null;
  const base = process.argv[2] || (owned = await serve(webDir)).url;
  const browser = await chromium.launch({
    headless: true,
    args: ['--use-gl=swiftshader', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist'],
  });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (error) => errors.push(String(error)));
    await page.goto(base, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);

    const text = await page.evaluate(async () => {
      const module = await import('./grove.js');
      return await module.grove_snow_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `snow smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.weight > 0, `snow weight is zero in winter: ${text}`);
    check(report.summer_zero === true, `snow weight was not zero in summer: ${text}`);
    check(report.amount_zero === true, `snow weight was not zero at amount 0: ${text}`);
    check(report.droop === true, `snow did not droop the crown: ${text}`);
    check(report.leaf_thin === true, `heavy snow did not thin the outer leaves: ${text}`);
    check(report.render_pixels > 0, `software preview ignored snow: ${text}`);
    check(report.glb_extras === true, `GLB extras missing the snow weight: ${text}`);
    check(report.obj_comment === true, `OBJ comment missing the snow weight: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `snow in browser: weight ${report.weight.toFixed(3)}, crown top ${report.height_plain.toFixed(3)} -> ${report.height_loaded.toFixed(3)} m, ` +
        `leaves thinned ${report.leaf_thin}, ${report.render_pixels} software pixels changed, ` +
        `GLB extras and OBJ comment carry the weight`,
    );

    // The review URL opens winter with the snow load on. It must boot with no
    // page errors, and out-of-range URLs must clamp.
    const review = new URL(
      '?preset=oak&season=winter&season-amount=1&snow=1&snow-load=0.8&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2000);
    check(errors.length === 0, `page errors on the snow URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?preset=oak&season=winter&season-amount=9&snow=1&snow-load=99&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the clamped snow URL: ${errors.join(' | ')}`);
    console.log('Snow load review URLs opened with no page errors');
  } finally {
    await browser.close();
    if (owned) {
      owned.server.close();
    }
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
