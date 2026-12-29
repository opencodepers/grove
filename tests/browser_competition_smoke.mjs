// Browser smoke test for the competition over time (same-layer shade, slower growth, die-out and
// survivor space).
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_competition_smoke_test()` on the wasm module. That export runs
// the same Rust smoke report as the desktop proof: the stand thins itself
// deterministically from the seed, forest.json carries per-tree survival and
// shade, the software preview and GLB differ, and one age change reuses the
// 8 m tiles.
//
// Run with: node tests/browser_forces_smoke.mjs [url]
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
      return await module.grove_competition_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `competition smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.deterministic === true, `same seed gave a different stand: ${text}`);
    check(report.dead > 0 && report.survivors > 0, `stand did not thin: ${text}`);
    check(report.shade_mean > 0, `no shade recorded: ${text}`);
    check(report.json_roundtrip === true, `forest.json missing survival or shade: ${text}`);
    check(report.render_pixels > 0, `software preview ignored competition: ${text}`);
    check(report.glb_differs === true, `GLB ignored competition: ${text}`);
    check(
      report.tile_rebuild && report.tile_rebuild.full_pass === false && report.tile_rebuild.trees_rebuilt < report.survivors,
      `one age change rebuilt too much: ${text}`,
    );
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `competition in browser: ${report.survivors} of ${report.trees} survive, mean shade ${report.shade_mean.toFixed(3)}, ` +
        `${report.render_pixels} software pixels changed, GLB ${report.glb_bytes} bytes differs, ` +
        `one age change rebuilt ${report.tile_rebuild.trees_rebuilt} trees in ${report.tile_rebuild.tiles} tiles`,
    );

    // The review URL opens Forest mode with competition on. It must boot with
    // no page errors, and out-of-range values from the URL must clamp.
    const review = new URL(
      '?mode=forest&competition=1&competition-strength=0.85&competition-shading=0.9&competition-die-out=0.18&forest-count=10&forest-width=20&forest-depth=20&forest-spacing=0.7&forest-age=42&forest-seed=41&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2000);
    check(errors.length === 0, `page errors on the competition URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?mode=forest&competition=1&forest-count=8&forest-width=18&forest-depth=18&forest-age=35&competition-strength=99&competition-shading=-5&competition-die-out=-1&competition-tolerance=7&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the clamped competition URL: ${errors.join(' | ')}`);
    console.log('Competition review URLs opened with no page errors');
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
