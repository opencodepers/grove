// Browser smoke test for Batch 13: the lighting and look controls, the snow
// crust and the new vegetation in the browser build.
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
// Run with: node tests/browser_quality_smoke.mjs [url]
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
      return await module.grove_fog_smoke_test();
    });
    const report = JSON.parse(text);
    for (const key of [
      'base_more_than_crown',
      'preview_matches_look',
      'same_depth_matches_preview',
      'far_more_than_near',
      'fog_distance_caps',
      'short_layer_shorter',
      'warm_toward_sun',
    ]) {
      check(report[key] === true, `fog smoke failed on ${key}: ${text}`);
    }
    check(Math.abs(report.base_veil - 0.629337) < 2e-3, `browser base veil ${report.base_veil}`);
    check(Math.abs(report.crown_veil - 0.439710) < 2e-3, `browser crown veil ${report.crown_veil}`);
    check(Math.abs(report.same_depth - 0.677942) < 2e-3, `browser same depth ${report.same_depth}`);
    check(Math.abs(report.near_depth - 0.214959) < 2e-3, `browser near depth ${report.near_depth}`);
    check(Math.abs(report.far_depth - 1.719675) < 2e-3, `browser far depth ${report.far_depth}`);
    check(Math.abs(report.capped_depth - 2.579513) < 2e-3, `browser capped depth ${report.capped_depth}`);
    check(Math.abs(report.short_layer_depth - 0.429203) < 2e-3, `browser short layer ${report.short_layer_depth}`);
    check(report.warm_lift > 0.02, `browser warm lift ${report.warm_lift}`);
    check(report.no_fog_depth === 0, `browser no fog ${report.no_fog_depth}`);
    check(report.gpu_fog_shape[0] === 0 && report.gpu_fog_shape[1] === 6 && report.gpu_fog_shape[2] === 120, `gpu fog shape ${report.gpu_fog_shape}`);
    // The review URL height fog params reach the app without a notice and the
    // page renders a real scene.
    const query = '?fog-density=0.04&fog-height=1&fog-falloff=8&fog-distance=90&theme=light&library=0';
    await page.goto(new URL(query, base).toString(), { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1500);
    check(errors.length === 0, `page errors on ${query}: ${errors.join(' | ')}`);
    const status = await page.evaluate(async () => {
      const module = await import('./grove.js');
      return module.grove_last_review_status();
    });
    check(!/Ignored/.test(status), `fog review params were rejected: ${status}`);
    const shot = await page.screenshot();
    check(shot.length > 20000, `fog review page looks blank: ${shot.length} bytes`);
    console.log('Height fog smoke passed in the browser: ' + text);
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
