// Browser smoke test for the Branch editor overrides.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_branch_overrides_smoke_test()` on the wasm module. That export
// runs the same Rust smoke report as the desktop proof: a hidden limb leaves
// the mesh with its leaves, a moved limb shifts by the exact offset, a leaf
// cluster swaps to a needle leaf, the overrides survive JSON, the software
// render changes, and the in-memory GLB export differs.
//
// Run with: node tests/browser_branch_overrides_smoke.mjs [url]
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
      return await module.grove_branch_overrides_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `branch overrides smoke report failed: ${text}`);
    check(report.hidden_drop >= 400, `hidden limb dropped too little: ${text}`);
    check(report.hidden_absent === true, `hidden limb still in the mesh: ${text}`);
    check(report.moved_exact === true, `moved limb did not shift exactly: ${text}`);
    check(report.leaf_swap_delta !== 0, `leaf swap did not change the leaves: ${text}`);
    check(report.json_roundtrip === true, `overrides did not round-trip JSON: ${text}`);
    check(report.render_pixels > 0, `software render ignored the overrides: ${text}`);
    check(report.glb_differs === true, `GLB export ignored the overrides: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `branch overrides in browser: branch ${report.hidden_branch} hidden (${report.hidden_drop} bark tris), ` +
        `branch ${report.moved_branch} moved exactly, leaf swap ${report.leaf_swap_delta} tris, ` +
        `${report.render_pixels} software pixels changed, GLB ${report.glb_bytes} bytes differs`,
    );

    // The review URL opens the Branch tool with a moved and scaled branch,
    // so the UI state used for the browser screenshots is checked to boot
    // cleanly.
    const review = new URL(
      '?branch-tool=1&branch-pick=branch:2&branch-offset=0.7,0.35,0.15&branch-scale=1.3&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the Branch editor URL: ${errors.join(' | ')}`);
    console.log('Branch editor review URL opened with no page errors');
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
