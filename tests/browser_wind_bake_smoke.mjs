// Browser smoke test for Batch 12, item 1: the wind and growth bakes in the
// browser export.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright,
// calls `grove_wind_growth_bake_smoke_test()` on the wasm module and captures
// the real browser downloads. The downloaded single-tree GLB and 20-tree
// forest GLB are parsed and their clip names, channel counts and
// `extras.grove` blocks are checked against the report.
//
// Run with: node tests/browser_wind_bake_smoke.mjs [url]

import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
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

// Read the JSON chunk of a binary glTF file.
function parseGlb(file) {
  const bytes = fs.readFileSync(file);
  check(bytes.length >= 20, `${path.basename(file)} is too short for a GLB`);
  check(bytes.readUInt32LE(0) === 0x46546c67, `${path.basename(file)} has no glTF magic`);
  check(bytes.readUInt32LE(4) === 2, `${path.basename(file)} is not glTF 2.0`);
  const length = bytes.readUInt32LE(8);
  check(length === bytes.length, `${path.basename(file)} length does not match the header`);
  const jsonLength = bytes.readUInt32LE(12);
  check(bytes.readUInt32LE(16) === 0x4e4f534a, `${path.basename(file)} has no JSON chunk`);
  return JSON.parse(bytes.subarray(20, 20 + jsonLength).toString('utf8'));
}

async function waitForDownloads(downloads, names, timeoutMs) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (names.every((name) => downloads.some((entry) => entry.name === name))) {
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(
    `downloads did not arrive: wanted ${names.join(', ')}, got ${downloads.map((d) => d.name).join(', ')}`,
  );
}

async function main() {
  const { chromium } = await import('playwright');
  let owned = null;
  const base = process.argv[2] || (owned = await serve(webDir)).url;
  const downloadDir = fs.mkdtempSync(path.join(os.tmpdir(), 'grove-browser-wind-'));
  const browser = await chromium.launch({
    headless: true,
    args: ['--use-gl=swiftshader', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist'],
  });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (error) => errors.push(String(error)));
    const downloads = [];
    page.on('download', async (download) => {
      const name = download.suggestedFilename();
      const file = path.join(downloadDir, name);
      try {
        await download.saveAs(file);
        downloads.push({ name, file });
      } catch (error) {
        errors.push(`download ${name}: ${error}`);
      }
    });
    await page.goto(base, { waitUntil: 'load', timeout: 120000 });
    await page.waitForFunction(() => !document.getElementById('grove-loading'), null, { timeout: 120000 });
    const text = await page.evaluate(async () => {
      const module = await import('./grove.js');
      return await module.grove_wind_growth_bake_smoke_test();
    });
    const report = JSON.parse(text);
    check(report.ok === true, `grove_wind_growth_bake_smoke_test failed: ${text}`);

    // The browser really downloaded the files through the Output row path.
    await waitForDownloads(
      downloads,
      ['grove_wind_growth.glb', 'forest.glb', 'forest.json', 'grove_wind_growth_obj.obj'],
      60000,
    );
    const fileOf = (name) => downloads.find((entry) => entry.name === name).file;

    // Single tree GLB: both clips on one skin, with channel counts and extras.
    const single = parseGlb(fileOf('grove_wind_growth.glb'));
    const singleAnimations = single.animations || [];
    const byName = (doc, name) => (doc.animations || []).find((clip) => clip.name === name);
    const windClip = byName(single, 'wind');
    const growthClip = byName(single, 'growth');
    check(windClip, `downloaded GLB has no wind clip: ${(single.animations || []).map((a) => a.name)}`);
    check(growthClip, `downloaded GLB has no growth clip: ${(single.animations || []).map((a) => a.name)}`);
    check(
      windClip.channels.length === report.bones && report.bones > 0,
      `wind channels ${windClip.channels.length} != bones ${report.bones}`,
    );
    check(
      windClip.channels.every((channel) => channel.target.path === 'rotation'),
      'wind must carry rotation channels only',
    );
    check(
      growthClip.channels.length === report.bones,
      `growth channels ${growthClip.channels.length} != bones ${report.bones}`,
    );
    check(
      growthClip.channels.every((channel) => channel.target.path === 'scale'),
      'growth must carry scale channels only',
    );
    check(windClip.channels.length === report.wind_channels, 'wind channel count differs from the report');
    check(growthClip.channels.length === report.growth_channels, 'growth channel count differs from the report');
    check(single.skins && single.skins.length === 1, 'both clips must share one skin');
    const windExtra = single.extras?.grove?.wind;
    const growthExtra = single.extras?.grove?.growth;
    check(windExtra, 'GLB has no extras.grove.wind block');
    check(growthExtra, 'GLB has no extras.grove.growth block');
    check(Math.abs(windExtra.seconds - 2.0) < 1e-4 && windExtra.fps === 30, `bad wind extras ${JSON.stringify(windExtra)}`);
    check(windExtra.keys === report.wind_keys, `wind keys ${windExtra.keys} != ${report.wind_keys}`);
    check(windExtra.bones === report.bones, `wind bones ${windExtra.bones} != ${report.bones}`);
    check(windClip.extras?.grove?.wind?.seconds === windExtra.seconds, 'wind clip has no extras.grove.wind block');
    check(growthClip.extras?.grove?.growth?.end_year > 0, 'growth clip has no extras.grove.growth block');
    check(growthExtra.end_year > 0 && growthExtra.lifespan > 0, `bad growth extras ${JSON.stringify(growthExtra)}`);

    // 20-tree forest GLB: the growth clip, and the wind bake dropped with a reason.
    const forest = parseGlb(fileOf('forest.glb'));
    const forestGrowth = byName(forest, 'growth');
    check(forestGrowth, 'forest GLB has no growth clip');
    check(forestGrowth.channels.length > 0, 'forest growth clip has no channels');
    check(
      forestGrowth.channels.every((channel) => channel.target.path === 'scale'),
      'forest growth must carry scale channels only',
    );
    const trees = forestGrowth.extras?.grove?.growth?.trees || [];
    check(trees.length === 20, `forest growth clip lists ${trees.length} trees, wanted 20`);
    check(forest.extras?.grove?.growth?.trees?.length === 20, 'forest GLB has no root extras.grove.growth block');
    const forestLog = report.log_forest.join('\n');
    check(
      report.log_forest.some((line) => line.startsWith('Bake:') && line.includes('drop wind bake')),
      `forest export log has no wind drop reason:\n${forestLog}`,
    );
    check(forestLog.includes('forest.glb'), `forest export log does not name forest.glb:\n${forestLog}`);

    // OBJ row: both bakes dropped with a reason in the log.
    const objLog = report.log_obj.join('\n');
    check(
      report.log_obj.some((line) => line.startsWith('Bake:') && line.includes('drop wind bake')),
      `OBJ export log has no wind drop reason:\n${objLog}`,
    );
    check(
      report.log_obj.some((line) => line.startsWith('Bake:') && line.includes('drop growth bake')),
      `OBJ export log has no growth drop reason:\n${objLog}`,
    );
    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log(
      `wind and growth bake in browser: downloaded ${downloads.map((d) => d.name).join(', ')}; ` +
        `single GLB clips ${singleAnimations.map((a) => `${a.name}(${a.channels.length} ch)`).join(', ')} on ${report.bones} bones; ` +
        `forest growth clip ${forestGrowth.channels.length} channels over ${trees.length} trees; ` +
        `wind drop logged for the forest and both drops for OBJ`,
    );
  } finally {
    await browser.close();
    if (owned) owned.server.close();
    fs.rmSync(downloadDir, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
