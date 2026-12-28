// Page and command have to say the same, sentence by sentence, in both languages: for the sample files, for entries of the real pieces, and for a project on GitHub.
// node tests/same_words.mjs PATH-OF-KNOWNFILE [FOLDER-OF-THE-PAGE]
// The page's own functions run here, without a browser: words, list, the core as a module, and what app.js has before it starts to draw.
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..'), program = process.argv[2], page = process.argv[3] || join(root, 'page');
if (!program || !existsSync(program)) { console.log('Usage: node tests/same_words.mjs PATH-OF-KNOWNFILE [FOLDER-OF-THE-PAGE]'); process.exit(2) }
let TODAY = '2026-12-28'; const text = p => readFileSync(p, 'utf8'), sha = b => createHash('sha256').update(b).digest('hex');

// ---- the page ----
const END = '// ---- drawing one answer ----', app = text(join(page, 'app.js'));
if (!app.includes(END)) throw new Error('app.js has no line "' + END + '" any more: this test needs a new place to cut');
const source = [text(join(root, 'words.js')), ...['words-page.js', '../core/door.js', 'door.js', 'finger.js', 'list.js', 'github.js'].map(f => text(join(page, f))), app.slice(0, app.indexOf(END))].join('\n');
class Day extends Date { constructor(...a) { a.length ? super(...a) : super(TODAY + 'T12:00:00Z') } static now() { return Date.parse(TODAY + 'T12:00:00Z') } }
let answers = {};
const fetchHere = async a => { const r = answers[a.replace('https://api.github.com/', '')]; return { status: r ? 200 : 404, headers: { get: () => null }, text: async () => JSON.stringify(r || {}) } };
const module = 'b64:' + readFileSync(join(root, 'core/dist/plain.wasm')).toString('base64');
const P = new Function('location', 'matchMedia', 'localStorage', 'Date', 'fetch', 'FORMS',
  source + '\nreturn { CORE, makeList, askProject, say, words, speak: l => { lang = l } }')({ search: '' }, () => ({ matches: false }), {}, Day, fetchHere, [module]);
const core = await P.CORE;
const spoken = (a, lang) => { P.speak(lang); const o = P.say(a), w = s => P.words(s, o.vars); return { headline: w(o.h), text: o.b.map(w), steps: o.s.map(w), note: o.n && w(o.n), limit: o.limit && w(o.limit) } };

// ---- the command ----
const run = (lang, args, env = {}) => new Promise(done => execFile(program, ['--json', '--lang', lang, ...args], { maxBuffer: 1e8, env: { ...process.env, KNOWNFILE_TODAY: TODAY, ...env } }, (_, out) => done(JSON.parse(out).files[0])));

let good = 0, bad = 0;
function same(what, p, c) {
  const pick = o => ({ headline: o.headline, text: o.text, steps: o.steps, note: o.note ?? null, limit: o.limit ?? null }), [x, y] = [pick(p), pick(c)];
  for (const k of Object.keys(x)) if (JSON.stringify(x[k]) === JSON.stringify(y[k])) good++; else { bad++; console.log(`BAD ${what}, ${k}\n    page    ${JSON.stringify(x[k])}\n    command ${JSON.stringify(y[k])}`) }
}

const lab = mkdtempSync(join(tmpdir(), 'knownfile-')), jobs = [];
const loadFrom = folder => async path => readFileSync(join(folder, path), 'utf8');
const samples = join(root, 'samples'), listFolder = join(samples, 'list/v1');
const rows = [...text(join(samples, 'expected.tsv')).trim().split('\n').slice(1).map(l => l.split('\t')).map(([file, quoted]) => [join(samples, 'files', file), JSON.parse(quoted)]), ...['1.bin', '2.bin'].map(f => [join(samples, 'part', f), 'VisitorLoader.exe']), ...['Firefox 162.0.2.dmg', 'Firefox Setup 162.0.2.exe'].map(n => [join(samples, 'files/17.bin'), n])];
for (const [i, [file, name]] of rows.entries()) jobs.push(async () => {
  const bytes = readFileSync(file);
  if (process.platform === 'win32' && /[<>:"/\\|?*]/.test(name)) return;
  mkdirSync(join(lab, String(i))); const path = join(lab, String(i), name); copyFileSync(file, path);
  const f = { name, size: bytes.length, hash: sha(bytes), head: bytes.subarray(0, 4096).toString('hex'), blob: new Blob([bytes]) }, early = core.ask({ do: 'before', name, size: f.size, folder: false });
  const a = early.key ? { ...early, file: f } : await P.makeList(loadFrom(listFolder)).decide(f);
  for (const lang of ['en', 'ar']) { const c = await run(lang, ['--offline', listFolder, path]); if (c.answer !== a.key) { bad++; console.log(`BAD ${file}: page ${a.key}, command ${c.answer}`) } same(`${file} ${lang}`, spoken(a, lang), c) }
});

// Real entries, by their fingerprint: long names, Arabic letters, makers with commas, everything that made-up files do not have.
const real = join(samples, 'real'), whole = join(lab, 'real'); mkdirSync(join(whole, 'p'), { recursive: true }); copyFileSync(join(listFolder, 'now.json'), join(whole, 'now.json'));
for (const f of readdirSync(join(real, 'p'))) { copyFileSync(join(real, 'p', f), join(whole, 'p', f));
  const lines = text(join(real, 'p', f)).trim().split('\n').slice(1), states = {};
  for (const l of lines) { const [rest, state, , , src] = l.split('\t'), kind = state + '|' + src; if ((states[kind] = (states[kind] || 0) + 1) > 2) continue;   // two of each kind are enough
    const hash = f.slice(0, 3) + rest + '0'.repeat(32);
    jobs.push(async () => { const a = await P.makeList(loadFrom(whole)).decide({ hash, typed: true });
      for (const lang of ['en', 'ar']) { const c = await run(lang, ['--offline', whole, '--fingerprint', hash]); if (c.answer !== a.key) { bad++; console.log(`BAD ${hash.slice(0, 32)}: page ${a.key}, command ${c.answer}`) }
        same(`${hash.slice(0, 32)} ${lang}`, spoken({ ...a, file: { ...a.file, name: c.file } }, lang), c) } }) } }
const work = () => Promise.all(Array.from({ length: 8 }, async () => { while (jobs.length) await jobs.pop()() }));
await work();
// A list that nobody has looked after for three weeks
TODAY = '2027-01-20';
for (const n of ['01', '02', '04', '05', '08', '12', '36']) jobs.push(async () => { const hash = sha(readFileSync(join(samples, `files/${n}.bin`))), a = await P.makeList(loadFrom(listFolder)).decide({ hash, typed: true });
  for (const lang of ['en', 'ar']) { const c = await run(lang, ['--offline', listFolder, '--fingerprint', hash]); same(`old list, ${n}, ${lang}`, spoken({ ...a, file: { ...a.file, name: c.file } }, lang), c) } });
await work(); TODAY = '2026-12-28';
// The same file twice
for (const n of ['01', '05', '07', '12', '31', '35']) { const row = rows[n - 1], names = [1, 2].map(i => { mkdirSync(join(lab, `twice${i}-${n}`)); const p = join(lab, `twice${i}-${n}`, i === 1 ? row[1] : row[1].replace(/(\.\w+)$/, ' (1)$1')); copyFileSync(row[0], p); return p }), bytes = readFileSync(row[0]);
  const f = i => ({ name: basename(names[i]), size: bytes.length, hash: sha(bytes), head: bytes.toString('hex'), blob: new Blob([bytes]) }), a = await P.makeList(loadFrom(listFolder)).decide(f(0));
  for (const lang of ['en', 'ar']) same(`twice ${n}, ${lang}`, spoken({ ...a, twice: { a: f(0).name, b: f(1).name } }, lang), await run(lang, ['--offline', listFolder, '--compare', ...names])) }

// ---- GitHub ----
const server = createServer((q, a) => { const r = answers[q.url.slice(1)]; a.statusCode = r ? 200 : 404; a.end(JSON.stringify(r || {})) });
await new Promise(r => server.listen(0, '127.0.0.1', r));
const mine = sha(readFileSync(join(samples, 'files/17.bin'))), other = 'b'.repeat(64);
const asset = (name, d, n = 12345) => ({ name, digest: d && 'sha256:' + d, download_count: n }), version = (tag_name, assets) => ({ tag_name, assets, draft: false, published_at: '2026-12-01T09:00:00Z' });
// The name of the archive has no piece in the samples, so the list gets an empty one.
const more = join(lab, 'more'); cpSync(listFolder, more, { recursive: true });
{ const piece = 'n/' + core.ask({ do: 'tidy', name: 'tool-2.zip' }).key.slice(0, 3); writeFileSync(join(more, piece + '.txt'), `#knownfile 1 ${piece} ${TODAY} 0\n`) }
const tool = { full_name: 'some/tool', created_at: '2019-05-14T00:00:00Z', stargazers_count: 1240, fork: false };
const cases = {
  found: [tool, [version('v2', [asset('a.exe', other)]), version('v1', [asset('b.exe', mine)])]],
  'found, young copy': [{ ...tool, fork: true, stargazers_count: 2, created_at: '2026-12-20T00:00:00Z' }, [version('v1', [asset('b.exe', mine)])]],
  'not found': [tool, [version('v2', [asset('a.exe', other)])]],
  'found, another name': [{ ...tool, full_name: 'new/home' }, [version('v1', [asset('b.exe', mine)])]],
  'found, a version of yesterday': [tool, [{ ...version('v1', [asset('b.exe', mine, 3)]), published_at: '2026-12-27T09:00:00Z' }]],
  'not found, another name': [{ ...tool, full_name: 'new/home' }, [version('v2', [asset('a.exe', other)])]],
  "GitHub's own archive": [tool, [version('v2', [asset('a.exe', other)])], 'tool-2.zip'],
  'not found, same name, files without fingerprint': [tool, [version('v2', [asset('SomethingNobodyKnows-1.2.3.exe', other), asset('old.exe', null)])]]
};
for (const [what, [p, r, name = 'SomethingNobodyKnows-1.2.3.exe']] of Object.entries(cases)) for (const lang of ['en', 'ar']) {
  const file = join(lab, name); copyFileSync(join(samples, 'files/17.bin'), file);
  answers = { 'repos/some/tool': p, 'repos/some/tool/releases?per_page=20': r, 'repos/some/tool/releases?per_page=20&page=1': r };
  const f = { name, hash: mine }, a = await P.askProject('some/tool', f);
  same(`GitHub, ${what}, ${lang}`, spoken(a, lang), await run(lang, ['--offline', more, '--project', 'some/tool', file], { KNOWNFILE_GITHUB: `http://127.0.0.1:${server.address().port}/` })) }
server.close(); rmSync(lab, { recursive: true, force: true });
console.log(`${good} parts of answers are the same, ${bad} are not`); process.exit(bad || good < 300 ? 1 : 0);
