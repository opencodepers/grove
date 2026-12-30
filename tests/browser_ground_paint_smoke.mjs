// Browser smoke test for ground cover painting: the same brush adds and
// erases ground species with falloff, the painted layer draws in viewport
// groups and the GLB, and strokes round-trip through forest.json.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_ground_paint_smoke_test()` on the wasm module.
//
// Run with: node tests/browser_ground_paint_smoke.mjs [url]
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
      return await module.grove_ground_paint_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `ground paint smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.before === 0, `bare ground was not empty: ${text}`);
    check(report.painted > 0, `no ground plant was placed: ${text}`);
    check(report.erased > 0 && report.erased < report.painted, `erase did not thin: ${text}`);
    check(report.inner_density > report.ring_density * 1.5, `falloff missing: ${text}`);
    check(report.ground_groups > 0, `no ground group in the viewport: ${text}`);
    check(report.stroke_roundtrip === true && report.stroke_count === 1, `forest.json round-trip failed: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `ground paint in browser: ${report.painted} flowers painted, ${report.erased} after erase, ` +
        `centre ${report.inner_density.toFixed(2)}/m2 vs rim ${report.ring_density.toFixed(2)}/m2, ` +
        `${report.ground_groups} ground groups, strokes round-trip through forest.json`,
    );
    const review = new URL(
      '?mode=forest&paint-target=ground&ground-species=flowers&ground-paint-demo=1&forest-count=10&forest-width=20&forest-depth=20&forest-seed=41&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2000);
    check(errors.length === 0, `page errors on the ground paint URL: ${errors.join(' | ')}`);
    const dark = new URL(
      '?mode=forest&paint-target=ground&ground-species=ferns&ground-paint-demo=1&forest-count=8&forest-width=18&forest-depth=18&forest-seed=41&theme=dark',
      base,
    ).toString();
    await page.goto(dark, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the dark ground paint URL: ${errors.join(' | ')}`);
    console.log('Ground paint review URLs opened with no page errors');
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
