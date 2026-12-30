// Browser smoke test for Batch 11: AO and normal bakes, the extended shader
// palette with its export report, and per-LOD materials in the wasm build.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls the three `grove_*_smoke_test()` exports on the wasm module.
//
// Run with: node tests/browser_batch11_smoke.mjs [url]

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

async function main() {
  const { chromium } = await import('playwright');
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
    await page.waitForFunction(() => !document.getElementById('grove-loading'), null, { timeout: 120000 });
    const call = async (name) => {
      const text = await page.evaluate(async (fn) => {
        const module = await import('./grove.js');
        return await module[fn]();
      }, name);
      const report = JSON.parse(text);
      check(report.ok === true, `${name} failed: ${text}`);
      return report;
    };
    const bakes = await call('grove_bakes_smoke_test');
    const shader = await call('grove_shader_depth_smoke_test');
    const lods = await call('grove_lod_materials_smoke_test');
    check(bakes.ao_min < 0.999, `AO did not darken: ${JSON.stringify(bakes)}`);
    check(shader.kinds === 24, `palette kinds: ${JSON.stringify(shader)}`);
    check(lods.lod1_leaves < lods.plain_lod1_leaves, `LOD 1 cards did not thin: ${JSON.stringify(lods)}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `batch 11 in browser: AO min ${bakes.ao_min.toFixed(3)}, bark PNG ${bakes.bark_png_bytes} B, ` +
        `${shader.kinds} shader kinds, ${shader.exact_nodes} exact and ${shader.baked_nodes} baked report nodes, ` +
        `LOD 1 leaves ${lods.lod1_leaves} vs ${lods.plain_lod1_leaves}, roughness ${lods.lod1_roughness}`,
    );
  } finally {
    await browser.close();
    if (owned) owned.server.close();
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
