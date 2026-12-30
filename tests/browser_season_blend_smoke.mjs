// Browser smoke test for Batch 12, item 3: the GPU seasonal transition in the
// browser build.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_season_blend_smoke_test()` on the wasm module. That export runs
// the same Rust season blend data the browser viewport shader receives in the
// wind uniform: the mid-blend colours, leaf density and snow equal the CPU
// season Amount reference at 0.5, the blend is active below 1 and off at 1,
// and a scene at blend 0.5 previews the mix while its settled season (what
// glTF export writes) stays the chosen one. The review URL opens the tree with
// Season blend set from the query string and must boot with no page errors.
//
// Run with: node tests/browser_season_blend_smoke.mjs [url]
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
      return await module.grove_season_blend_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `season blend smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.active_at_half === true, `the blend at 0.5 is not active: ${text}`);
    check(report.active_at_one === false, `the blend at 1.0 is still active: ${text}`);
    check(report.round_trip === true, `the scene JSON did not round-trip the blend fields: ${text}`);
    check(report.colour_error <= 1e-5, `mid-blend colours are off: ${text}`);
    check(report.density_error <= 1e-5, `mid-blend leaf density is off: ${text}`);
    check(report.snow_error <= 1e-5, `mid-blend snow is off: ${text}`);
    check(
      JSON.stringify(report.preview_leaf) === JSON.stringify(report.expected_preview_leaf),
      `the preview is not the 0.5 mix: ${text}`,
    );
    check(
      JSON.stringify(report.settled_leaf) !== JSON.stringify(report.preview_leaf),
      `the settled season equals the preview mix: ${text}`,
    );
    const sizes = await page.evaluate(() => ({
      width: window.innerWidth,
      height: window.innerHeight,
    }));
    check(sizes.width === 1440 && sizes.height === 900, `viewport size: ${JSON.stringify(sizes)}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `Season blend in browser: mid leaf density ${report.mid_leaf_density.toFixed(3)} and snow ` +
        `${report.mid_snow.toFixed(3)} equal the CPU mix (colour error ${report.colour_error}), ` +
        `settled leaf ${JSON.stringify(report.settled_leaf)} vs preview leaf ` +
        `${JSON.stringify(report.preview_leaf)}, scene round-trip ${report.round_trip}`,
    );

    // The review URL opens the tree with Season blend set from the query
    // string. It must boot with no page errors, and out-of-range values must
    // clamp instead of failing.
    const review = new URL(
      '?preset=oak&season=winter&season-amount=1&season-blend=0.5&season-blend-seconds=2&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(2000);
    check(errors.length === 0, `page errors on the season blend URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?preset=oak&season=winter&season-blend=5&season-blend-seconds=99&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the clamped season blend URL: ${errors.join(' | ')}`);
    console.log('Season blend review URLs opened with no page errors');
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
