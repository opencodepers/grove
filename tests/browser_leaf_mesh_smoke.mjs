// Browser smoke test for the Leaf mesh editor.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_leaf_mesh_smoke_test()` on the wasm module. That export runs
// the same Rust smoke report as the desktop proof: a drawn star leaf changes
// the leaf mesh, reaches the software render and the GLB export, the built-in
// leaf texture resolves to a real atlas, the shape library saves, lists and
// deletes a shape in browser storage, and palm, bamboo and bluebell take the
// same custom leaf.
//
// Run with: node tests/browser_leaf_mesh_smoke.mjs [url]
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
      return await module.grove_leaf_mesh_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `leaf mesh smoke report failed: ${text}`);
    check(
      report.custom_leaf_tris > report.base_leaf_tris,
      `custom leaf did not grow the leaf mesh: ${text}`,
    );
    check(report.forms_checked === 3, `palm, bamboo and bluebell were not all checked: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(report.json_roundtrip === true, `custom leaf did not round-trip JSON: ${text}`);
    check(report.render_pixels > 0, `software render ignored the custom leaf: ${text}`);
    check(report.glb_differs === true, `GLB export ignored the custom leaf: ${text}`);
    check(report.texture_atlas_ok === true, `built-in leaf texture atlas failed: ${text}`);
    check(report.library_roundtrip === true, `shape library round trip failed: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `leaf mesh in browser: oak leaves ${report.base_leaf_tris} -> ${report.custom_leaf_tris} tris, ` +
        `forms ${report.forms_checked} checked, ${report.render_pixels} software pixels changed, ` +
        `GLB ${report.glb_bytes} bytes differs, texture ${report.texture_pixels} pixels differ, ` +
        `library round trip ${report.library_roundtrip}`,
    );
    const remaining = await page.evaluate(() => {
      const raw = window.localStorage.getItem('grove_leaf_shapes_v1');
      return raw ? JSON.parse(raw).length : 0;
    });
    check(remaining === 0, `the smoke shape was left in browser storage: ${remaining}`);

    // The review URL opens the Leaf mesh editor on the drawn star leaf with
    // the veined texture applied and two saved library shapes. It must boot
    // with no page errors and keep the library in browser storage.
    const review = new URL(
      '?window=leaf-editor&species-library=oak&leaf-drawn=star&leaf-texture=veined&leaf-apply=1&leaf-demo-library=1&theme=light',
      base,
    ).toString();
    await page.goto(review, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on the Leaf mesh editor URL: ${errors.join(' | ')}`);
    const library = await page.evaluate(() => {
      const raw = window.localStorage.getItem('grove_leaf_shapes_v1');
      return raw ? JSON.parse(raw).map((shape) => ({ name: shape.name, texture: shape.texture })) : [];
    });
    check(
      library.length === 2 &&
        library.some((shape) => shape.name === 'Star leaf' && shape.texture === 'gold') &&
        library.some((shape) => shape.name === 'Lance leaf' && shape.texture === 'frost'),
      `the library shapes did not persist in browser storage: ${JSON.stringify(library)}`,
    );
    console.log('Leaf mesh editor review URL opened with no page errors; library persisted in browser storage');
    await page.evaluate(() => window.localStorage.removeItem('grove_leaf_shapes_v1'));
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
