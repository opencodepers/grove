// Browser smoke test for the species library.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// calls `grove_species_library_smoke_test()` on the wasm module. That export
// runs the same Rust smoke report as the desktop test: every one of the 58
// built-in species builds a mesh, builds a real leaf mesh, renders a non-blank
// software thumbnail, and writes a GLB and an OBJ in memory in the browser.
//
// Run with: node tests/browser_species_smoke.mjs [url]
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
      return await module.grove_species_library_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.species === 58, `expected 58 species: ${text}`);
    check(report.groups === 11, `expected 11 groups: ${text}`);
    check(report.built === 58, `expected 58 built meshes: ${text}`);
    check(report.rendered === 58, `expected 58 software thumbnails: ${text}`);
    check(report.distinct_shapes === 58, `expected 58 distinct shapes: ${text}`);
    check(report.glb_exports === 58, `expected 58 GLB exports in the browser: ${text}`);
    check(report.obj_exports === 58, `expected 58 OBJ exports in the browser: ${text}`);
    check(Array.isArray(report.failed) && report.failed.length === 0, `failed: ${text}`);
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `species library in browser: ${report.built} built, ${report.rendered} thumbnails, ` +
        `${report.glb_exports} GLB and ${report.obj_exports} OBJ exports, ${report.species} species in ${report.groups} groups`,
    );

    // Reusable species traits in the browser: presets, engine coverage,
    // generation change, species-file round trip, rejection message, advanced
    // override round trip and ecosystem placement from trait tolerances.
    const traitText = await page.evaluate(async () => {
      const module = await import('./grove.js');
      return await module.grove_traits_smoke_test();
    });
    const traitReport = JSON.parse(traitText);
    check(traitReport.presets >= 8, `expected at least 8 trait presets: ${traitText}`);
    check(traitReport.presets_valid === true, `presets valid: ${traitText}`);
    check(traitReport.engines_covered === traitReport.engines, `all engines covered: ${traitText}`);
    check(traitReport.generation_changed === true, `traits change the mesh: ${traitText}`);
    check(traitReport.round_trip === true, `traits survive a species file round trip: ${traitText}`);
    check(traitReport.rejection_actionable === true, `incompatible traits rejected with an actionable message: ${traitText}`);
    check(traitReport.rejected_unchanged === true, `rejected traits leave the species unchanged: ${traitText}`);
    check(traitReport.override_accepts === true, `advanced override accepts the combination: ${traitText}`);
    check(traitReport.override_round_trip === true, `advanced override survives a species file round trip: ${traitText}`);
    check(traitReport.placement_changed === true, `trait tolerances change ecosystem placement: ${traitText}`);
    check(
      traitReport.species_with_traits === traitReport.species_total && traitReport.species_total === 58,
      `every species carries traits: ${traitText}`,
    );
    console.log(
      `traits in browser: ${traitReport.presets} presets across ${traitReport.engines_covered} engines, ` +
        `placement ${traitReport.dry_placed} -> ${traitReport.neutral_placed} trees`,
    );

    // The review URL opens the Species browser filtered to a group, so the
    // UI state used for the browser screenshots is checked to boot cleanly.
    // Palms, succulents and colonies cover an old group and the new pass-9
    // groups with their new species.
    for (const group of ['palm', 'succulent', 'colony']) {
      const review = new URL(
        `?window=species-browser&species-group=${group}&theme=light`,
        base,
      ).toString();
      await page.goto(review, { waitUntil: 'load', timeout: 120000 });
      await waitForBoot(page);
      await page.waitForTimeout(1200);
      check(errors.length === 0, `page errors on the filtered Species browser (${group}): ${errors.join(' | ')}`);
    }
    console.log('filtered Species browser URLs opened with no page errors');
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
