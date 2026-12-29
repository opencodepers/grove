// Browser smoke test for the procedural habit controls (gravity droop,
// wind-swept lean and clipped forms).
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_habit_smoke_test()` on the wasm module. That export runs the
// same Rust smoke report as the desktop proof: droop lowers outer leaves,
// wind sweep moves the crown, pollard, hedge, ball, cone and cube fit their
// volumes, JSON round-trips, the software render changes and the GLB differs.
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
      return await module.grove_habit_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `habit smoke report failed: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.clips_checked === 5, `not all five clipped forms built: ${text}`);
    check(report.droop_outer_drop > 0.25, `droop did not lower the outer crown: ${text}`);
    check(report.wind_shift_mean > 0.15, `wind sweep did not move the crown: ${text}`);
    check(report.json_roundtrip === true, `habit did not round-trip JSON: ${text}`);
    check(report.render_pixels > 0, `software render ignored the habit: ${text}`);
    check(report.glb_differs === true, `GLB export ignored the habit: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `habit in browser: ${report.clips_checked} clipped forms fit, droop drop ${report.droop_outer_drop.toFixed(3)} m, ` +
        `wind shift ${report.wind_shift_mean.toFixed(3)} m, ${report.render_pixels} software pixels changed, ` +
        `GLB ${report.glb_bytes} bytes differs, JSON round trip ${report.json_roundtrip}`,
    );

    // The review URL opens a clipped topiary ball with droop and wind set. It
    // must boot with no page errors, and bad values in the URL must clamp and
    // still boot.
    const review = new URL(
      '?species-library=oak&habit-droop=0.85&habit-wind=0.8&habit-wind-dir=30&habit-clip=ball&habit-height=1.2&habit-radius=1.4&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the habit URL: ${errors.join(' | ')}`);
    const clamped = new URL(
      '?species-library=oak&habit-clip=cone&habit-height=99&habit-radius=0&habit-droop=9&theme=dark',
      base,
    ).toString();
    await page.goto(clamped, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1000);
    check(errors.length === 0, `page errors on the clamped habit URL: ${errors.join(' | ')}`);
    console.log('Habit review URLs opened with no page errors');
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
