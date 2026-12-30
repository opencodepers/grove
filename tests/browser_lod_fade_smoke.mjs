// Browser smoke test for Batch 12, item 2: the instanced LOD crossfade in the
// browser build.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_lod_fade_smoke_test()` on the wasm module. That export runs the
// same Rust forest plan the browser viewport draws with: a tree inside the
// fade band sits in two LOD groups with complementary weights, a tree outside
// it in one, the draw calls stay at one call per material part, and LOD fade 0
// is the hard switch. The review URL opens Forest mode with a fade set from
// the query string and must boot with no page errors.
//
// Run with: node tests/browser_lod_fade_smoke.mjs [url]
// If no URL is given the script serves ./dist-web on a free local port.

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
      return await module.grove_lod_fade_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `LOD fade smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.both_levels === true, `inside the band one level only: ${text}`);
    check(report.weights_ok === true, `band weights are not complementary: ${text}`);
    check(report.fade_zero_hard === true, `fade 0 is not the hard switch: ${text}`);
    check(report.single_tree_targets === 2, `the single-tree preview did not fade: ${text}`);
    check(report.band_inside >= 2, `the sweep crossed no band: ${text}`);
    check(report.weights_per_tree === true, `a tree in the band missed a LOD: ${text}`);
    check(
      report.flat_draw_calls === true && report.draw_calls_inside === report.band_groups * 2,
      `draw calls did not stay flat: ${text}`,
    );
    check(
      report.draw_calls_outside === report.groups_outside * 2,
      `outside the band the draw calls are not one call per part: ${text}`,
    );
    check(report.hard_plan_outside === true, `outside the band the fade plan differs from the hard switch: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `LOD crossfade in browser: ${report.band_inside} trees inside the band drawn in ` +
        `${report.band_groups} groups and ${report.draw_calls_inside} draw calls, ` +
        `${report.groups_outside} groups and ${report.draw_calls_outside} calls outside ` +
        `(one call per tree would be ${report.draw_calls_inside * 2} or more), ` +
        `${report.instance_bytes_inside} instance bytes inside, ${report.instance_bytes} per tree`,
    );

    // The review URL opens Forest mode with the fade set from the query
    // string. It must boot with no page errors, and an out-of-range value must
    // clamp instead of failing.
    const review = new URL(
      '?mode=forest&lod-fade=0.12&forest-count=10&forest-width=24&forest-depth=20&forest-age=40&forest-seed=41&forest-scroll=930&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2000);
    check(errors.length === 0, `page errors on the LOD fade URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?mode=forest&lod-fade=9&forest-count=6&forest-width=18&forest-depth=18&forest-age=35&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the clamped LOD fade URL: ${errors.join(' | ')}`);
    console.log('LOD fade review URLs opened with no page errors');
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
