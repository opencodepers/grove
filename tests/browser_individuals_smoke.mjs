// Browser smoke test for the Individuals library.
//
// It serves the built browser app (`dist-web`, make it with
// `tools/build-web.sh dist-web`), opens it in Chromium through Playwright,
// saves two real captured individuals to IndexedDB, reloads the page, lists
// and opens them, renames one, places one back into a forest, exports and
// re-imports the whole library file, deletes one, and repeats the list after
// IndexedDB is removed so the localStorage fallback is proved too.
//
// Run with: node tests/browser_individuals_smoke.mjs [url]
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

async function callExport(page, name) {
  const text = await page.evaluate(async (fn) => {
    const module = await import('./grove.js');
    return await module[fn]();
  }, name);
  const value = JSON.parse(text);
  if (!value.ok) {
    throw new Error(`${name} failed: ${JSON.stringify(value)}`);
  }
  return value;
}

async function indexedDbNames(page) {
  return await page.evaluate(async () => {
    return await new Promise((resolve, reject) => {
      const request = window.indexedDB.open('grove_individuals_db', 1);
      request.onupgradeneeded = () => {
        const db = request.result;
        if (!db.objectStoreNames.contains('individuals')) {
          db.createObjectStore('individuals', { keyPath: 'name' });
        }
      };
      request.onerror = () => reject(request.error || new Error('open failed'));
      request.onsuccess = () => {
        const db = request.result;
        const tx = db.transaction('individuals', 'readonly');
        const all = tx.objectStore('individuals').getAll();
        all.onerror = () => reject(all.error || new Error('read failed'));
        all.onsuccess = () => {
          const names = (all.result || []).map((row) => row.name).sort();
          db.close();
          resolve(names);
        };
      };
    });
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
  const url = process.argv[2] || (owned = await serve(webDir)).url;
  const browser = await chromium.launch({
    headless: true,
    args: ['--use-gl=swiftshader', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist'],
  });
  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (error) => errors.push(String(error)));
    await page.goto(url, { waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);

    // Start from a clean local store so the test is repeatable.
    await page.evaluate(async () => {
      window.localStorage.removeItem('grove_individuals_library_v1');
      await new Promise((resolve) => {
        const request = window.indexedDB.deleteDatabase('grove_individuals_db');
        request.onsuccess = request.onerror = request.onblocked = () => resolve();
      });
    });
    await page.reload({ waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);

    // Save two real captured individuals into IndexedDB (and its mirror).
    const saved = await callExport(page, 'grove_individuals_smoke_save');
    check(saved.saved.length === 2, `expected 2 saved entries, got ${JSON.stringify(saved)}`);
    const idbAfterSave = await indexedDbNames(page);
    check(
      idbAfterSave.includes('Smoke oak') && idbAfterSave.includes('Smoke birch'),
      `IndexedDB rows after save: ${JSON.stringify(idbAfterSave)}`,
    );
    console.log('saved:', saved.saved.join(', '), '| IndexedDB:', idbAfterSave.join(', '));

    // Reload the page: the library must come back from IndexedDB.
    await page.reload({ waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    const verified = await callExport(page, 'grove_individuals_smoke_verify');
    check(
      verified.listed.includes('Smoke oak') && verified.listed.includes('Smoke birch'),
      `list after reload: ${JSON.stringify(verified.listed)}`,
    );
    check(verified.opened.name === 'Smoke oak', `opened: ${JSON.stringify(verified.opened)}`);
    check(
      verified.opened.seed === 17 && verified.opened.age === 36 && verified.opened.params_form === 'Tree',
      `opened individual did not round trip: ${JSON.stringify(verified.opened)}`,
    );
    check(
      verified.renamed_list.includes('Smoke oak renamed') && !verified.renamed_list.includes('Smoke oak'),
      `renamed list: ${JSON.stringify(verified.renamed_list)}`,
    );
    check(
      verified.placed.name === 'Smoke birch' && verified.placed.share === 1,
      `placed: ${JSON.stringify(verified.placed)}`,
    );
    check(verified.library_file.count === 2, `library file: ${JSON.stringify(verified.library_file)}`);
    check(
      verified.final_list.includes('Smoke birch') && !verified.final_list.includes('Smoke oak renamed'),
      `final list after delete: ${JSON.stringify(verified.final_list)}`,
    );
    console.log(
      'after reload: listed', verified.listed.join(', '),
      '| opened', verified.opened.name,
      '| renamed', verified.renamed_list.join(', '),
      '| placed', verified.placed.name,
      '| library file', verified.library_file.bytes, 'bytes',
    );

    // localStorage fallback: save again, remove IndexedDB, reload, list.
    await callExport(page, 'grove_individuals_smoke_save');
    await page.evaluate(async () => {
      await new Promise((resolve) => {
        const request = window.indexedDB.deleteDatabase('grove_individuals_db');
        request.onsuccess = request.onerror = request.onblocked = () => resolve();
      });
    });
    await page.reload({ waitUntil: 'load', timeout: 120000 });
    await waitForBoot(page);
    // The same loader and verify step, now with IndexedDB removed.
    const fallback = await callExport(page, 'grove_individuals_smoke_verify');
    check(
      fallback.listed.includes('Smoke oak') && fallback.listed.includes('Smoke birch'),
      `localStorage fallback list: ${JSON.stringify(fallback.listed)}`,
    );
    console.log('localStorage fallback:', fallback.listed.join(', '));

    check(errors.length === 0, `page errors: ${errors.join(' | ')}`);
    console.log('browser Individuals smoke test: PASS');
  } finally {
    await browser.close();
    if (owned) {
      owned.server.close();
    }
  }
}

main().catch((error) => {
  console.error(error.message || error);
  process.exit(1);
});
