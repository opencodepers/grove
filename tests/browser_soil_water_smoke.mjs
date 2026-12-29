// Browser smoke test for the soil and water fields under the forest.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_soil_smoke_test()` on the wasm module. That export runs the
// same Rust smoke report as the desktop proof: the seeded field is
// deterministic, shallow or dry ground shrinks trees, thins their leaves and
// stops them, the software preview and GLB differ, and forest.json carries
// per-tree soil values.
//
// Run with: node tests/browser_soil_water_smoke.mjs [url]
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
      return await module.grove_soil_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `soil smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.deterministic === true, `same seed gave a different field: ${text}`);
    check(report.off_identity === true, `soil off changed a tree: ${text}`);
    check(report.reduced > 0, `soil field did not reduce any tree: ${text}`);
    check(report.stopped > 0, `shallow/dry field did not stop any tree: ${text}`);
    check(report.leaf_thin === true, `soil did not thin any leaf mesh: ${text}`);
    check(report.leaf_mean < 0.95, `leaf density did not drop: ${text}`);
    check(report.render_pixels > 0, `software preview ignored soil: ${text}`);
    check(report.glb_differs === true, `GLB ignored soil: ${text}`);
    check(report.json_roundtrip === true, `forest.json missing per-tree soil: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `soil in browser: ${report.reduced} of ${report.trees} trees reduced, ${report.stopped} stopped, ` +
        `mean leaf ${report.leaf_mean.toFixed(3)}, ${report.render_pixels} software pixels changed, ` +
        `GLB ${report.glb_bytes} bytes differs, forest.json carries per-tree soil`,
    );

    // The review URL opens Forest mode with soil on. It must boot with no page
    // errors, and out-of-range values from the URL must clamp.
    const review = new URL(
      '?mode=forest&soil=1&soil-seed=41&soil-scale=18&soil-depth-min=0.08&soil-depth-max=1.8&soil-quality-min=0.2&soil-quality-max=0.9&soil-water-min=0.35&soil-water-max=2.2&soil-preview=quality&forest-count=10&forest-width=20&forest-depth=20&forest-spacing=0.7&forest-age=42&forest-seed=41&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2000);
    check(errors.length === 0, `page errors on the soil URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?mode=forest&soil=1&forest-count=8&forest-width=18&forest-depth=18&forest-age=35&soil-scale=9999&soil-depth-min=-4&soil-depth-max=99&soil-quality-min=-2&soil-quality-max=8&soil-water-min=-3&soil-water-max=40&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the clamped soil URL: ${errors.join(' | ')}`);
    console.log('Soil and water review URLs opened with no page errors');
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
