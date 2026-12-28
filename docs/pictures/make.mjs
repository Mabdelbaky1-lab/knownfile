// Takes the pictures of the README and page/card.png from the finished page: node docs/pictures/make.mjs (after core/build.sh and node page/build.mjs; needs Chrome)
// The file in the picture is a made-up one from samples/, chosen the way a person does it.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url)), root = join(here, '../..'), web = join(root, 'dist/web');
const chrome = [process.env.CHROME_BIN, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/usr/bin/google-chrome'].find(p => p && existsSync(p));
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.woff2': 'font/woff2' };
const server = createServer((q, a) => { const path = new URL(q.url, 'http://x').pathname, base = path.startsWith('/list/') ? join(root, 'samples') : web, p = normalize(join(base, path === '/' ? 'index.html' : path));
  if (!p.startsWith(base + sep) || !existsSync(p)) { a.statusCode = 404; return a.end() } a.setHeader('content-type', TYPES[extname(p)] || 'text/plain'); a.end(readFileSync(p)) });
await new Promise(r => server.listen(0, '127.0.0.1', r)); const address = `http://127.0.0.1:${server.address().port}/`;
const lab = mkdtempSync(join(tmpdir(), 'knownfile-')), file = join(lab, 'HelloTool-2.4.1-setup.exe'); copyFileSync(join(root, 'samples/files/01.bin'), file);

const browser = spawn(chrome, ['--headless=new', '--no-first-run', '--hide-scrollbars', '--remote-debugging-port=0', '--user-data-dir=' + join(lab, 'profile'), 'about:blank'], { stdio: 'ignore' });
const wait = ms => new Promise(r => setTimeout(r, ms)), ready = join(lab, 'profile/DevToolsActivePort'); for (let i = 0; i < 100 && !existsSync(ready); i++) await wait(100);
const port = readFileSync(ready, 'utf8').split('\n')[0], tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === 'page');
const line = new WebSocket(tab.webSocketDebuggerUrl); await new Promise(r => { line.onopen = r }); let n = 0; const open = new Map();
line.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { open.get(d.id)(d.error ? Promise.reject(new Error(d.error.message)) : d.result); open.delete(d.id) } };
const cdp = (method, params = {}) => new Promise(r => { open.set(++n, r); line.send(JSON.stringify({ id: n, method, params })) });
const js = async expression => (await cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result.value;
try {
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1120, height: 1000, deviceScaleFactor: 2, mobile: false });
  await cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'light' }, { name: 'prefers-reduced-motion', value: 'reduce' }] });
  for (const lang of ['en', 'ar']) {
    await cdp('Page.navigate', { url: `${address}?lang=${lang}` }); await wait(1200); await js('document.fonts.ready.then(() => 1)');
    const { root: doc } = await cdp('DOM.getDocument'), { nodeId } = await cdp('DOM.querySelector', { nodeId: doc.nodeId, selector: '#one' });
    await cdp('DOM.setFileInputFiles', { nodeId, files: [file] });
    for (let i = 0; i < 100 && !(await js(`!document.querySelector('#answer').hidden`)); i++) await wait(100);
    await wait(500); await js('scrollTo(0, 0)');
    const end = await js(`Math.ceil(document.querySelector('#answer .steps').getBoundingClientRect().bottom + 24)`);
    const { data } = await cdp('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 1120, height: end, scale: 1 }, captureBeyondViewport: true });
    writeFileSync(join(here, `known-${lang}.png`), Buffer.from(data, 'base64')); console.log(`known-${lang}.png, 1120 x ${end}`);
  }
  // The picture that other sites show beside a link to the page. Build the page once more afterwards.
  await cdp('Page.navigate', { url: `${address}?lang=en` }); await wait(1200);
  const card = await js(`drawPicture({ tone: 'blue', hash: '9b697f65ecc2d9b0152f5ee96d72dde5', chip: NAME.both, head: W.en.h1, go: W.en.about, small: W.en.share.lim, on: 'Free, in English and Arabic.', at: '', address: PUBLIC.replace(/^https:\\/\\/|\\/$/g, ''), made: '', rtl: false }).then(c => c.toDataURL('image/png'))`);
  writeFileSync(join(root, 'page/card.png'), Buffer.from(card.split(',')[1], 'base64')); console.log('page/card.png');
} finally { line.close(); browser.kill(); server.close(); await wait(500); rmSync(lab, { recursive: true, force: true, maxRetries: 5 }) }
