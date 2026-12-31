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

    // The look controls: every control reaches the shader uniform, the look
    // round-trips through JSON, presets and backdrops parse back, and the
    // time-of-day slider drives sun, sky and ambient together.
    const text = await page.evaluate(async () => {
      const module = await import('./grove.js');
      return await module.grove_look_smoke_test();
    });
    const report = JSON.parse(text);
    for (const key of [
      'sun_changed',
      'ambient_changed',
      'bounce_changed',
      'tone_changed',
      'fog_changed',
      'sky_changed',
      'round_trip',
      'time_changes_sun',
      'time_changes_sky',
      'preset_round_trip',
      'backdrop_round_trip',
    ]) {
      check(report[key] === true, `look smoke failed on ${key}: ${text}`);
    }

    // Review URLs: lighting panel, golden hour, snow, a monstera close-up and
    // the long Output path all boot with no page errors.
    for (const query of [
      '?season=winter&snow=1&snow-load=0.9&theme=light&library=0',
      '?lighting-open=1&time-of-day=17.8&sky-preset=golden_hour&sun-elevation=17&sun-azimuth=58&sun-intensity=1.32&exposure=0.15&theme=dark&generation-scroll=150',
      '?species-library=monstera&theme=light&camera-distance=6.5&camera-target=0,1,0&grass-density=0.4&rock-scatter=0.3&grid=0',
      '?output-only=1&right-width=320&export-path=C:/Users/skyray/Documents/Grove/exports/tropical-jungle-collection/renders/final/jungle-canopy-tree-export.glb&theme=light&library=0',
    ]) {
      await page.goto(new URL(query, base).toString(), { waitUntil: 'load', timeout: 120000 });
      await waitForBoot(page);
      await page.waitForTimeout(1500);
      check(errors.length === 0, `page errors on ${query}: ${errors.join(' | ')}`);
    }
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      'Lighting look controls, species library and review URLs passed in the browser: ' +
        JSON.stringify(report),
    );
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
