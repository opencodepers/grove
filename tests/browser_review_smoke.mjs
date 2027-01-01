// Browser smoke test for the review URL guards.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// proves:
// - a review URL with an unknown `ecosystem-preset=` still boots and renders
//   a scene (the page is not blank and there is no page error or trap),
// - the status bar says that the app fell back to the default scene,
// - unknown or missing species, forest species, built-in presets and local
//   file parameters all fall back to the default scene with a message,
// - out-of-range numbers clamp and bad number text is ignored with a note,
// - a valid ecosystem preset (small area) and a valid forest URL still load.
//
// Run with: node tests/browser_review_smoke.mjs [url]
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

// Screenshot the page and count coloured pixels inside the browser window.
// A blank page after a wasm trap has almost no distinct colours and is tiny.
async function sceneStats(page, screenshot) {
  const base64 = screenshot.toString('base64');
  return await page.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = document.createElement('canvas');
    const width = 240;
    const height = Math.round((image.height / image.width) * width);
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    context.drawImage(image, 0, 0, width, height);
    const pixels = context.getImageData(0, 0, width, height).data;
    const colours = new Set();
    let coloured = 0;
    let total = 0;
    for (let y = 0; y < height; y += 2) {
      for (let x = 0; x < width; x += 2) {
        const at = (y * width + x) * 4;
        const r = pixels[at];
        const g = pixels[at + 1];
        const b = pixels[at + 2];
        colours.add(`${r >> 4},${g >> 4},${b >> 4}`);
        const bright = r + g + b;
        const spread = Math.max(r, g, b) - Math.min(r, g, b);
        if (bright > 40 && bright < 740 && (spread > 18 || bright < 620)) {
          coloured += 1;
        }
        total += 1;
      }
    }
    return { width: image.width, height: image.height, distinct: colours.size, colouredShare: coloured / total };
  }, base64);
}

async function load(page, base, query, errors) {
  errors.length = 0;
  await page.goto(new URL(query, base).toString(), { waitUntil: 'load', timeout: 120000 });
  await waitForBoot(page);
  await page.waitForTimeout(800);
  check(errors.length === 0, `page errors on ${query}: ${errors.join(' | ')}`);
}

async function status(page) {
  return await page.evaluate(async () => {
    const module = await import('./grove.js');
    return module.grove_last_review_status();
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
    args: [
      '--no-sandbox',
      '--disable-dev-shm-usage',
      '--use-gl=swiftshader',
      '--enable-unsafe-webgpu',
      '--ignore-gpu-blocklist',
    ],
  });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (error) => errors.push(String(error)));

    // 1. The reported crash: an unknown ecosystem preset in a review URL.
    await load(page, base, '?ecosystem-preset=No+Such+Preset&theme=light', errors);
    const report = JSON.parse(
      await page.evaluate(async () => {
        const module = await import('./grove.js');
        return module.grove_review_url_smoke_test();
      }),
    );
    check(report.ok === true, `review URL smoke report failed: ${JSON.stringify(report)}`);
    const badEcoStatus = await status(page);
    check(
      badEcoStatus.includes('Unknown ecosystem preset') &&
        badEcoStatus.includes('No Such Preset') &&
        badEcoStatus.includes('Showing the default scene'),
      `status bar did not name the fallback: ${badEcoStatus}`,
    );
    const badEcoShot = await page.screenshot();
    const badEcoStats = await sceneStats(page, badEcoShot);
    check(badEcoShot.length > 60_000, `the page looks blank after a bad preset (${badEcoShot.length} bytes)`);
    check(
      badEcoStats.distinct >= 40 && badEcoStats.colouredShare >= 0.12,
      `the scene did not render after a bad preset: ${JSON.stringify(badEcoStats)}`,
    );

    // 2. Unknown or missing selectors all fall back to the default scene.
    const fallbackQueries = [
      ['?ecosystem-preset=', ['Missing ecosystem preset', 'Showing the default scene']],
      ['?species-library=NoSuchSpecies&theme=light', ['Unknown species', 'Showing the default scene']],
      ['?species=NoSuchSpecies', ['Unknown species', 'Showing the default scene']],
      [
        '?mode=forest&forest-species=oak,NoSuchSpecies&theme=light',
        ['Unknown forest species', 'Showing the default scene'],
      ],
      ['?preset=NoSuchPreset&theme=light', ['Unknown preset', 'Showing the default scene']],
      [
        '?forest-file=C:/tmp/forest.json&theme=light',
        ['cannot open local file', 'Showing the default scene'],
      ],
      ['?scene-file=scene.json', ['cannot open local file', 'Showing the default scene']],
      ['?preset-file=preset.json', ['cannot open local file', 'Showing the default scene']],
    ];
    for (const [query, needles] of fallbackQueries) {
      await load(page, base, query, errors);
      const line = await status(page);
      for (const needle of needles) {
        check(line.includes(needle), `status for ${query} is missing "${needle}": ${line}`);
      }
      check(errors.length === 0, `page errors on ${query}: ${errors.join(' | ')}`);
    }

    // 3. Out-of-range numbers clamp; bad number text falls back with a note.
    await load(
      page,
      base,
      '?exposure=99&sun-elevation=999&forest-count=-5&fog-density=abc&theme=light',
      errors,
    );
    const clampStatus = await status(page);
    check(
      clampStatus.includes('fog-density') && clampStatus.includes('not a number'),
      `bad number did not leave a note: ${clampStatus}`,
    );
    check(errors.length === 0, `page errors on clamped look: ${errors.join(' | ')}`);

    // 4. A valid small ecosystem preset and a valid forest URL still work.
    await load(
      page,
      base,
      '?ecosystem-preset=Oak+woodland&ecosystem-width=20&ecosystem-depth=20&ecosystem-density=0.25&theme=light',
      errors,
    );
    const ecoStatus = await status(page);
    check(
      ecoStatus.includes('Loaded ecosystem') && ecoStatus.includes('Oak woodland'),
      `valid ecosystem preset did not load: ${ecoStatus}`,
    );
    const ecoStats = await sceneStats(page, await page.screenshot());
    check(ecoStats.distinct >= 40, `ecosystem forest did not render: ${JSON.stringify(ecoStats)}`);

    await load(page, base, '?mode=forest&forest-species=oak&forest-count=2&theme=light', errors);
    const forestStatus = await status(page);
    check(forestStatus.includes('Forest mode'), `valid forest URL did not load: ${forestStatus}`);
    const forestStats = await sceneStats(page, await page.screenshot());
    check(forestStats.distinct >= 40, `forest stand did not render: ${JSON.stringify(forestStats)}`);

    console.log(
      'Review URL guards passed in the browser: ' +
        JSON.stringify({
          badEcoBytes: badEcoShot.length,
          badEcoStats,
          badEcoStatus,
          clampStatus,
          ecoStatus,
          forestStatus,
        }),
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
