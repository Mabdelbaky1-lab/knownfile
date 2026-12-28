// Runs page/test/suite.js in real browsers, without a window. No tools of other people: a small server, the browser, and the page itself reports.
//   node page/test/run.mjs [chrome|edge|firefox|safari|serve] [--only TEXT] [--fault NAME] [--port N]
// "serve" only starts the server and prints the address. "safari" is Safari's engine on a Mac (needs swift).
// --fault puts a mistake into the page on purpose: then the tests have to fail. page/test/faults.mjs does that with all of them.
import { createServer } from 'node:http';
import { readFileSync, existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { spawn, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { dirname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url)), root = join(here, '../..'), args = process.argv.slice(2);
const option = n => { const i = args.indexOf('--' + n); return i < 0 ? '' : args[i + 1] };
const which = args[0] && !args[0].startsWith('--') ? args[0] : 'chrome', web = join(process.env.KNOWNFILE_DIST || join(root, 'dist'), 'web');

export const FAULTS = {
  'a piece that did not load counts as empty': ["return s } catch { return null }", "return s } catch { return /^[pn]/.test(path) ? `#knownfile 1 ${path.replace(/^p\\/|\\.txt$/g, '')} ${today()} 0\\n` : null }"],
  'the last answer of the list is kept for ever': ['forget() { kept.clear() }', 'forget() {}'],
  'names go in as HTML': ["el('bdi', { class: String(s).length <= 22 && 'nb', dir }, seen(s))", "(b => { b.innerHTML = seen(s); return b })(el('bdi'))"],
  'turning signs are obeyed': ["el('bdi', { class: String(s).length <= 22 && 'nb', dir }, seen(s))", "el('bdi', {}, String(s))"],
  'a link can praise': ["[...PLAIN_KINDS, ...PLAIN_WHYS].includes(q.get('kind'))", 'true'],
  'the link holds the name': ['return `${base}#file=${a.file.hash}`', 'return `${base}#file=${a.file.hash}&name=${a.file.name}`'],
  'the host learns the fingerprint': ['fetch(base + path,', 'fetch(base + path + "?" + (view.f || "9b697f65ecc2d9b0"),'],
  'GitHub is asked without a press': ["if (p === 'g') box.append(...githubForm(a));", "if (p === 'g') { box.append(...githubForm(a)); askApi('https://api.github.com/repos/a/b') }"],
  'a comparison ignores the list': ["tone(a) === 'red' || (same && SAYS_MORE.includes(a.key))", 'false'],
  'two copies of a file with the wrong inside are praised': ["same && SAYS_MORE.includes(a.key)", 'false'],
  'the line on top contradicts the steps': ["show(p); mood(a)", 'show(p)'],
  'no word about phones': ["a.phone && el(", 'false && el('],
  'the disguise is named, the program inside is not': ["if (k === 'disguised' && e)", 'if (false)'],
  'nobody says that the entry may belong to another maker': ["for (const d of doubts) o.b.push(w.doubt[d]);", ''],
  'the program part of a loader is never counted': ['f.part = f.blob ?', 'f.part = false ?'],
  'one part of the list stands still and nobody says so': ['> 7 * 864e5', '> 7e9 * 864e5'],
  'the old list is not mentioned': ['a.stale && el(', 'false && el('],
  'one text is missing in Arabic': ["noopen: 'وضع الملف هنا لا يفتحه.'", 'noopen: undefined'],
  'grey text is too pale': null,
  'the answer is too wide': null
};
const fault = option('fault');
function served(name, data) {
  if (!fault) return data;
  if (!(fault in FAULTS)) throw new Error('no such fault: ' + fault);
  if (name === 'style.css' && fault === 'grey text is too pale') return String(data).replace('--soft:#545a7a', '--soft:#a5a9bd');
  if (name === 'style.css' && fault === 'the answer is too wide') return data + '.words{min-width:420px}';
  if (name === 'page.js' && FAULTS[fault]) { const [from, to] = FAULTS[fault], s = String(data); if (!s.includes(from)) throw new Error('the fault finds nothing to change: ' + fault); return s.replaceAll(from, () => to) }
  return data;
}

// ---- the sample files and the texts ----
const samples = readFileSync(join(root, 'samples/expected.tsv'), 'utf8').trim().split('\n').slice(1).map(l => l.split('\t')).map(([file, name, key, hash]) => ({ file, name: JSON.parse(name), key, hash, data: readFileSync(join(root, 'samples/files', file)).toString('base64') }));
const parts = readFileSync(join(root, 'samples/part/expected.tsv'), 'utf8').trim().split('\n').slice(1).map(l => l.split('\t')).map(([file, name, hash, part]) => ({ name, hash, part, data: readFileSync(join(root, 'samples/part', file)).toString('base64') }));
const { W } = new Function(readFileSync(join(root, 'words.js'), 'utf8') + '\n' + readFileSync(join(root, 'page/words-page.js'), 'utf8') + '\nreturn { W }')();
const big = createHash('sha256').update(Buffer.alloc(60 << 20, 97)).digest('hex');

// ---- the server: the page as on the web, the sample list, and switches for things that go wrong ----
const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', wasm: 'application/wasm', woff2: 'font/woff2', txt: 'text/plain; charset=utf-8', tsv: 'text/plain; charset=utf-8', json: 'application/json', png: 'image/png' };
let state = { list: 'on', names: 'on', modules: 'on', cut: 'off', behind: 'off', day: '', winget: '' }, log = [], report;
const reported = new Promise(r => { report = r });
const EDITION = JSON.parse(readFileSync(join(root, 'samples/list/v1/now.json'), 'utf8')).edition;
const MISSING = 'da3';   // the piece that is missing on purpose, see samples/README.md
function listFile(p) {
  if (state.list === 'off') return null;
  if (state.names === 'off' && p.startsWith('n/')) return 404;
  const f = join(root, 'samples/list/v1', p);
  let s = existsSync(f) ? readFileSync(f, 'utf8') : null;
  if (s === null) { const m = /^(p|n)\/([0-9a-f]{3})\.txt$/.exec(p); if (!m || p === `p/${MISSING}.txt`) return 404; s = `#knownfile 1 ${m[1] === 'n' ? 'n/' : ''}${m[2]} 2026-12-28 0 ${EDITION}\n` }
  if (state.cut === 'on' && p !== 'now.json') return s.slice(0, -9);
  if (state.behind === 'on' && p !== 'now.json') return s.replace(EDITION, '0000000a');
  if (state.day) s = p === 'now.json' ? s.replace(/("(?:day|earliest)": ")[^"]+/g, '$1' + state.day) : s.replace(/^(#knownfile 1 \S+ )\S+/, '$1' + state.day);
  if (p === 'now.json') { const j = JSON.parse(s); j.sources = { winget: state.winget || j.day, cask: j.day, scoop: j.day, own: j.day }; s = JSON.stringify(j) }
  return s;
}
const server = createServer((q, a) => {
  const u = new URL(q.url, 'http://x'), send = (code, body, type) => { a.writeHead(code, { 'content-type': type || 'text/plain', 'cache-control': 'no-store' }); a.end(body) };
  if (u.pathname === '/control') {
    for (const [k, v] of u.searchParams) { if (k in state) state[k] = v; if (k === 'log' && v === 'clear') log = []; if (k === 'step' && args.includes('--verbose')) console.log('  ' + v) }
    return send(200, JSON.stringify(log), TYPES.json);
  }
  if (u.pathname === '/result') { let b = ''; q.on('data', d => { b += d }); q.on('end', () => { send(200, ''); report(JSON.parse(b)) }); return }
  if (u.pathname === '/test/') return send(200, readFileSync(join(here, 'index.html')), TYPES.html);
  if (u.pathname === '/test/suite.js') return send(200, ['../weave.js', '../../core/door.js', 'suite.js'].map(f => readFileSync(join(here, f), 'utf8')).join('\n').replace('/*BIG*/', big), TYPES.js);
  if (u.pathname === '/test/data.json') return send(200, JSON.stringify({ samples, parts, words: W }), TYPES.json);
  log.push(decodeURIComponent(q.url));
  if (u.pathname.startsWith('/list/v1/')) { const s = listFile(u.pathname.slice(9)); return s === null ? q.socket.destroy() : s === 404 ? send(404, 'not here') : send(200, s, TYPES.txt) }
  if (/\.wasm$/.test(u.pathname) && state.modules === 'off') return send(404, 'not here');
  const p = normalize(join(web, u.pathname === '/' ? 'index.html' : u.pathname));
  if (!p.startsWith(web + sep) || !existsSync(p)) return send(404, 'not here');
  const name = p.slice(web.length + 1);
  send(200, served(name, readFileSync(p)), TYPES[name.split('.').pop()]);
});

// ---- the browsers ----
const first = l => l.find(p => p && existsSync(p));
const inPath = n => { try { return execFileSync(process.platform === 'win32' ? 'where' : 'which', [n], { encoding: 'utf8' }).split(/\r?\n/)[0] } catch { return '' } };
const PLACES = {
  chrome: () => first([process.env.CHROME_BIN, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', 'C:/Program Files/Google/Chrome/Application/chrome.exe', inPath('google-chrome'), inPath('chromium')]),
  edge: () => first([process.env.EDGE_BIN, 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe', '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge', inPath('microsoft-edge')]),
  firefox: () => first([process.env.FIREFOX_BIN, 'C:/Program Files/Mozilla Firefox/firefox.exe', '/Applications/Firefox.app/Contents/MacOS/firefox', inPath('firefox')])
};
function start(url, dir) {
  if (which === 'safari') return spawn('swift', [join(here, 'safari.swift'), url], { stdio: ['ignore', 'inherit', 'ignore'] });
  const bin = PLACES[which] && PLACES[which](); if (!bin) throw new Error('not found: ' + which);
  if (which === 'firefox') { writeFileSync(join(dir, 'user.js'), 'user_pref("browser.shell.checkDefaultBrowser",false);\nuser_pref("datareporting.policy.dataSubmissionEnabled",false);\nuser_pref("browser.aboutwelcome.enabled",false);\n'); return spawn(bin, ['--headless', '--no-remote', '--profile', dir, url], { stdio: 'ignore' }) }
  return spawn(bin, ['--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--window-size=1500,1000', '--user-data-dir=' + dir, url], { stdio: 'ignore' });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await new Promise(r => server.listen(+option('port') || 0, 'localhost', r));
  const only = option('only'), url = `http://localhost:${server.address().port}/test/${only ? '?only=' + encodeURIComponent(only) : ''}`;
  if (which === 'serve') console.log(url.replace('test/', ''), 'and', url);
  else {
    const dir = mkdtempSync(join(tmpdir(), 'knownfile-')), child = start(url, dir);
    child.on('error', e => { console.log(String(e)); process.exit(2) });
    const got = await Promise.race([reported, new Promise(r => setTimeout(r, 200e3, null))]);
    child.kill(); await new Promise(r => setTimeout(r, 700)); try { rmSync(dir, { recursive: true, force: true, maxRetries: 5 }) } catch { /* the browser still writes */ }
    if (!got) { console.log(which + ': no result after 200 seconds'); process.exit(2) }
    const bad = got.results.filter(r => r.error);
    for (const r of got.results) if (r.error || !fault) console.log(r.error ? 'BAD ' : 'ok  ', r.name, r.error ? ': ' + r.error : `(${r.ms} ms)`);
    console.log(`${which}: ${got.results.length - bad.length} of ${got.results.length} right. ${got.agent}`);
    process.exit(bad.length || !got.results.length ? 1 : 0);
  }
}
