// Browser smoke test for the universal vegetation architecture (pass 8).
//
// It serves the built browser app (`dist-web`, made with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright and
// proves:
// - the plant graph wasm export builds both engines with stable ids, organ
//   attachment output and legacy migration,
// - the organ library wasm export covers every organ kind with real geometry,
// - the species descriptor wasm export creates, saves, reopens, shares,
//   migrates a v1 species and prepares a mixed ecosystem entry,
// - the morphology engines wasm export builds all ten engines with valid
//   graphs, distinct shapes, deterministic seeds, variation and graph JSON,
// - the authoring wasm export runs the whole workflow (author, save species,
//   place in an ecosystem, edit it there, export) in the browser build,
// - the Plant architecture and Authoring workspace review URLs open every tab
//   in the browser build,
// - a custom species created in the browser is saved in localStorage with the
//   shared descriptor format and can be reopened from the library list.
//
// Run with: node tests/browser_plant_arch_smoke.mjs [url]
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

    const reports = await page.evaluate(async () => {
      const module = await import('./grove.js');
      return {
        graph: await module.grove_plant_graph_smoke_test(),
        organs: await module.grove_organ_library_smoke_test(),
        species: await module.grove_species_descriptor_smoke_test(),
        engines: await module.grove_morphology_engines_smoke_test(),
        authoring: await module.grove_authoring_smoke_test(),
      };
    });
    const graph = JSON.parse(reports.graph);
    const organs = JSON.parse(reports.organs);
    const species = JSON.parse(reports.species);
    const engines = JSON.parse(reports.engines);
    const authoring = JSON.parse(reports.authoring);
    check(graph.ok === true, `plant graph smoke failed: ${reports.graph}`);
    check(graph.distinct_engines === true, `plant graph engines not distinct: ${reports.graph}`);
    check(graph.stable_ids === true, `plant graph ids not stable: ${reports.graph}`);
    check(graph.extra_organ_geometry === true, `plant graph organ output failed: ${reports.graph}`);
    check(graph.legacy_migrated === true, `plant graph migration failed: ${reports.graph}`);
    check(organs.ok === true, `organ library smoke failed: ${reports.organs}`);
    check(organs.kinds_covered === 23, `organ kinds not covered: ${reports.organs}`);
    check(species.ok === true, `species descriptor smoke failed: ${reports.species}`);
    check(species.reopened === true, `custom species did not reopen: ${reports.species}`);
    check(species.migration_v1 === true, `species v1 migration failed: ${reports.species}`);
    check(species.shared_mixed_ecosystem === true, `shared species failed: ${reports.species}`);
    check(engines.ok === true, `morphology engine smoke failed: ${reports.engines}`);
    check(engines.engines === 10, `morphology engine count was ${engines.engines}`);
    check(engines.distinct_shapes === 10, `engine shapes not distinct: ${reports.engines}`);
    check(engines.forms_covered === 16, `engine forms covered was ${engines.forms_covered}`);
    for (const entry of engines.entries) {
      check(entry.ok === true, `engine ${entry.id} failed: ${JSON.stringify(entry)}`);
    }
    check(authoring.ok === true, `authoring workspace smoke failed: ${reports.authoring}`);
    check(authoring.workspaces === 5, `authoring workspaces was ${authoring.workspaces}`);
    check(
      Array.isArray(authoring.steps) && authoring.steps.length === 5,
      `authoring steps were ${JSON.stringify(authoring.steps)}`,
    );
    check(authoring.linked_instances === 3, `authoring linked instances was ${authoring.linked_instances}`);
    check(authoring.graph_changed === true, `authoring graph did not change: ${reports.authoring}`);
    check(authoring.saved_round_trip === true, `authoring species did not round-trip: ${reports.authoring}`);
    console.log(
      `plant architecture in browser: graph ${graph.tree.axes} tree axes / ${graph.tree.organs} organs, ` +
        `${graph.forms.axes} form axes; organ library ${organs.definitions} defs / ${organs.kinds_covered} kinds / ` +
        `${organs.sample_triangles} tris; custom species ${species.id} (${species.json_bytes} bytes JSON); ` +
        `${engines.engines} morphology engines / ${engines.distinct_shapes} shapes / ${engines.forms_covered} forms; ` +
        `authoring workflow ${authoring.steps.join(' > ')} (${authoring.linked_instances} linked instances, ` +
        `${authoring.glb_bytes} bytes GLB)`,
    );
    check(errors.length === 0, `page errors after wasm smoke: ${errors.join(' | ')}`);

    // Organ library and plant graph review URLs must boot without errors.
    for (const query of [
      '?species-library=bluebell&window=plant-arch&plant-arch-tab=graph&organ-demo=1&theme=light',
      '?species-library=bluebell&window=plant-arch&plant-arch-tab=organs&organ-demo=1&theme=dark',
      '?species-library=bluebell&window=plant-arch&plant-arch-tab=engines&theme=light',
      '?species-library=lavender&window=authoring&authoring-tab=studio&theme=light',
      '?species-library=lavender&window=authoring&authoring-tab=ecosystem&authoring-demo=1&theme=dark',
    ]) {
      await page.goto(new URL(query, base).toString(), { waitUntil: 'load', timeout: 120000 });
      await waitForBoot(page);
      await page.waitForTimeout(600);
      check(errors.length === 0, `page errors on ${query}: ${errors.join(' | ')}`);
      const loaded = await page.evaluate(() => document.body.innerText.length > 20);
      check(loaded, `page was blank on ${query}`);
    }
    console.log('plant graph and organ library review URLs opened with no errors');

    // Species descriptor review URL creates and saves a custom species in
    // browser storage, using the same descriptor format as the desktop app.
    const speciesUrl = new URL(
      '?species-library=bluebell&window=plant-arch&plant-arch-tab=species&organ-demo=1&custom-species-demo=1&custom-species-name=Garden+bluebell&theme=light',
      base,
    ).toString();
    await page.goto(speciesUrl, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    await page.waitForTimeout(1200);
    check(errors.length === 0, `page errors on species descriptor URL: ${errors.join(' | ')}`);
    const stored = await page.evaluate(() => {
      const raw = window.localStorage.getItem('grove_custom_species_v2');
      if (!raw) return null;
      return JSON.parse(raw).map((entry) => ({
        id: entry.id,
        name: entry.name,
        version: entry.version,
        organs: Array.isArray(entry.organs) ? entry.organs.length : -1,
        builder: entry.morphology?.builder ?? '',
        hasGraph: Boolean(entry.plant_graph),
        graphVersion: entry.plant_graph?.version ?? null,
        engine: entry.plant_graph?.engine ?? '',
      }));
    });
    check(stored && stored.length >= 1, `custom species was not saved in browser storage: ${JSON.stringify(stored)}`);
    const custom = stored.find((entry) => entry.name === 'Garden bluebell');
    check(custom, `Garden bluebell missing from browser library: ${JSON.stringify(stored)}`);
    check(custom.version === 2, `custom species version was ${custom.version}`);
    check(custom.organs === 3, `custom species organs was ${custom.organs}`);
    check(custom.builder.endsWith('_custom'), `custom morphology builder was ${custom.builder}`);
    check(custom.hasGraph && custom.graphVersion === 1, `custom graph missing: ${JSON.stringify(custom)}`);
    console.log(
      `species descriptor review URL saved custom species ${custom.id} in browser storage ` +
        `(${custom.organs} organs, ${custom.engine} graph v${custom.graphVersion})`,
    );

    await page.evaluate(() => {
      window.localStorage.removeItem('grove_custom_species_v2');
      window.localStorage.removeItem('grove_last_plant_graph');
    });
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
