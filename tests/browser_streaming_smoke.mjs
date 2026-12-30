// Browser smoke test for streaming large forests: only visible tiles are
// resident, a camera move enters and leaves tiles and a small edit touches one
// tile.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_streaming_smoke_test()` on the wasm module.
//
// Run with: node tests/browser_streaming_smoke.mjs [url]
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
      return await module.grove_streaming_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `streaming smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.total_tiles > 1 && report.total_trees > 0, `no indexed forest: ${text}`);
    check(report.near_tiles > 0 && report.near_tiles < report.total_tiles, `only visible tiles: ${text}`);
    check(report.near_trees > 0 && report.near_trees < report.total_trees, `only visible trees: ${text}`);
    check(report.far_tiles < report.near_tiles, `camera move kept the same tiles: ${text}`);
    check(JSON.stringify(report.touched_tiles) === '[[0,0]]', `a 4 m dab touched ${JSON.stringify(report.touched_tiles)}`);
    check(report.added_trees > 0, `the dab added no tree: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `streaming in browser: ${report.near_tiles} of ${report.total_tiles} tiles and ` +
        `${report.near_trees} of ${report.total_trees} trees resident, far camera ${report.far_tiles} tiles, ` +
        `one dab touched ${JSON.stringify(report.touched_tiles)} and added ${report.added_trees} trees`,
    );
    const review = new URL(
      '?mode=forest&streaming=1&streaming-tile=32&streaming-view=80&forest-count=8000&forest-width=1200&forest-depth=1200&forest-spacing=0&forest-cluster=0&forest-seed=41&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2500);
    check(errors.length === 0, `page errors on the streaming URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?mode=forest&streaming=1&streaming-tile=999&streaming-view=1&forest-count=8&forest-width=18&forest-depth=18&forest-seed=41&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the clamped streaming URL: ${errors.join(' | ')}`);
    console.log('Streaming review URLs opened with no page errors');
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
