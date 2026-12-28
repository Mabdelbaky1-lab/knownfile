// The command, as a person uses it: the sample files, folders, GitHub, a list that does not come, broken arguments.
// node tests/command.mjs PATH-OF-KNOWNFILE. Nothing goes to the internet: list and GitHub are played by a small server on this computer.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, truncateSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..'), program = process.argv[2];
if (!program || !existsSync(program)) { console.log('Usage: node tests/command.mjs PATH-OF-KNOWNFILE'); process.exit(2) }
const { W } = new Function(readFileSync(join(root, 'words.js'), 'utf8') + '\nreturn { W }')();
const lab = mkdtempSync(join(tmpdir(), 'knownfile-')), list = join(root, 'samples/list/v1'), windows = process.platform === 'win32';
let good = 0, bad = 0;
const is = (what, a, b) => { if (JSON.stringify(a) === JSON.stringify(b)) good++; else { bad++; console.log(`BAD ${what}\n    is        ${JSON.stringify(a)}\n    should be ${JSON.stringify(b)}`) } };
const ok = (what, yes) => is(what, !!yes, true);

const run = (args, env = {}) => new Promise((done, fail) => {
  const p = spawn(program, args, { env: { ...process.env, LANG: 'en_US.UTF-8', LC_ALL: '', KNOWNFILE_TODAY: '2026-12-28', KNOWNFILE_LIST: 'http://127.0.0.1:9/', KNOWNFILE_GITHUB: 'http://127.0.0.1:9/', ...env }, stdio: ['ignore', 'pipe', 'pipe'] });
  let out = '', err = ''; p.stdout.setEncoding('utf8').on('data', d => out += d); p.stderr.setEncoding('utf8').on('data', d => err += d);
  p.on('error', fail).on('close', exit => done({ exit, out, err })) });
const asked = async (args, env) => { const r = await run(['--json', ...args], env); try { r.json = JSON.parse(r.out); r.one = r.json.files[0] } catch { ok('JSON from ' + args.join(' '), false); r.json = { files: [{}] }; r.one = {} } return r };

// ---- the sample files ----
const samples = readFileSync(join(root, 'samples/expected.tsv'), 'utf8').trim().split('\n').slice(1).map(l => { const [file, name, answer, hash] = l.split('\t'); return { file, name: JSON.parse(name), answer, hash } });
const CODE = { known: 0, old: 0, unknown: 3, visitor: 3, script: 3, noprogram: 3, fresh: 4, replaced: 4, nameclue: 4, withdrawn: 5, disguised: 5, listfail: 2, empty: 2, unfinished: 2 };
const place = {}, all = [];
for (const [i, s] of samples.entries()) {
  if (windows && /[<>:"/\\|?*]/.test(s.name)) continue; // Windows allows no such name
  mkdirSync(join(lab, String(i))); s.path = join(lab, String(i), s.name); copyFileSync(join(root, 'samples/files', s.file), s.path); place[s.file.slice(0, 2)] = s.path; all.push(s) }
is('number of samples', samples.length, 41);
const CLOSER = { 35: 'doubt', 36: 'doubt', 39: 'starter', 40: 'macros' }, label = s => CLOSER[s.file.slice(0, 2)] || s.answer, code = s => label(s) === 'doubt' ? 4 : CODE[s.answer];   // the same answer with words of its own
await Promise.all(all.map(async s => {
  const r = await asked(['--lang', 'en', '--offline', list, s.path]), a = r.one;
  is(`answer for ${s.file} ${JSON.stringify(s.name)}`, a.answer, s.answer);
  is('exit code for ' + s.file, r.exit, code(s));
  is('name of ' + s.file, a.file, s.name);
  if (!['empty', 'unfinished'].includes(s.answer)) is('fingerprint of ' + s.file, a.sha256, s.hash);
  is('label of ' + s.file, a.label, W.en.chip[label(s)]);
  const ar = (await asked(['--lang', 'ar', '--offline', list, s.path])).one; is('Arabic label of ' + s.file, ar.label, W.ar.chip[label(s)]);
  for (const x of [a, ar]) ok(`no open field, no ** in ${s.file}`, !/[{}]|\*\*|undefined/.test([x.headline, ...x.text, ...x.steps, x.note, x.limit].join(' ').replaceAll(s.name, '')));
  const shown = await run(['--lang', 'ar', '--offline', list, s.path]); is('exit code in the terminal for ' + s.file, shown.exit, code(s));
  ok(`the terminal gets no control signs from ${s.file}`, !/[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u202a-\u202e]/.test(shown.out));
}));
const text = async (n, lang = 'en') => (await asked(['--lang', lang, '--offline', list, place[n]])).one;
is('a known file', (await text('01')).text, ['It is exactly the file that Microsoft’s public list winget records under this name (entry SampleMaker.HelloTool), taken from example.com. It has been on the list since 7 November 2026.']);
ok('and asks whether the entry belongs to the maker', (await text('01')).steps[1].startsWith('Does the entry SampleMaker.HelloTool belong to the maker you expect?'));
for (const [n, name] of [['31', 'Remote Help 9.6'], ['32', 'Remote Help 9.5'], ['33', 'Remote Help 9.7']]) if (place[n]) { const r = await text(n); is('a disguise that the list knows, ' + n, [r.answer, r.steps[0], r.text[1].startsWith(`Inside is ${name}, and Microsoft’s public list winget knows it.`)], ['disguised', 'Do not open it.', true]) }
ok('an entry with the name of another maker', (await text('35')).text.join().includes('An older entry with the name Twin belongs to another maker.'));
is('taken off by a change that speaks of a harmful program', (r => [r.report, r.text[1]])(await text('36')), ['https://example.com/change', 'The change that took it off speaks of a harmful program. Nobody here has read the report yet.']);
ok('apps for phones', (await text('41')).text.includes(W.en.unknown.phone) && (await text('41', 'ar')).text.includes(W.ar.unknown.phone) && !(await text('17')).text.includes(W.en.unknown.phone));
for (const n of ['12', '05']) ok('right name or replaced: a way out, and how to look at the signature ' + n, (await text(n)).steps.at(-1).startsWith('The same file again from the maker’s own site?') && (await run(['--lang', 'en', '--offline', list, place[n]])).out.includes(W.en.sig.h));
ok('two programs, both named', (await text('11')).text.join().includes('Twin Pro 7.0'));
ok('a miss begins with "That is not a warning"', (await text('17')).text[0].startsWith('That is not a warning.') && (await text('17', 'ar')).text[0].startsWith('هذا ليس تحذيرًا.'));
is('a miss with a known name says so', (await text('16')).text.length, 2);
is('taken off: the report', (await text('07')).report, 'https://example.com/report');
ok('taken off: who and when', (await text('07')).text[0].endsWith('the people who keep that list took it off on 5 June 2026.'));
if (!windows) ok('a turning sign is shown as a mark', (await run(['--offline', list, place['22']])).out.includes('photo\ufffdgnp.exe'));

// ---- a loader that is made anew for each visitor: the same program, never "the same file" ----
const loaders = readFileSync(join(root, 'samples/part/expected.tsv'), 'utf8').trim().split('\n').slice(1).map(l => l.split('\t'));
for (const [from, name, hash, part] of loaders) {
  mkdirSync(join(lab, 'part' + from)); const p = join(lab, 'part' + from, name); copyFileSync(join(root, 'samples/part', from), p); const r = await asked(['--offline', list, p]);
  is('loader ' + from, [r.exit, r.one.answer, r.one.headline, r.one.sha256, r.one.entry.hash], [4, 'part', 'This is the same program as Visitor Loader', hash, part.slice(0, 32)]);
  ok('it never says "same file" or "exactly"', !/same file|exactly|complete and unchanged/.test([r.one.headline, ...r.one.text, ...r.one.steps].join()));
  is('the fingerprint without the signature part is no fingerprint of a file', (await asked(['--offline', list, '--fingerprint', part])).one.answer, 'unknown');
}
{ const b = readFileSync(join(root, 'samples/part/1.bin')), q = join(lab, 'changed.exe'); b[4000] ^= 1; writeFileSync(q, b); is('one letter of the program changed', (await asked(['--offline', list, q])).one.answer === 'part', false);
  const long = join(lab, 'longer.exe'); writeFileSync(long, Buffer.concat([readFileSync(join(root, 'samples/part/1.bin')), Buffer.from('more')])); is('something hangs behind the signature', (await asked(['--offline', list, long])).one.answer === 'part', false) }

for (const [n, mac] of [['Firefox 162.0.2.dmg', true], ['Firefox Setup 162.0.2 (1).exe', false]]) {
  const p = join(lab, n); copyFileSync(join(root, 'samples/files/17.bin'), p); const r = await asked(['--offline', list, p]);
  is(n + ' is changed for each visitor too', [r.exit, r.one.answer, r.one.steps.length], [3, 'visitor', mac ? 3 : 2]); is('and Windows is only named for Windows', /Windows/.test((await run(['--offline', list, p])).out), !mac);
}

// ---- days ----
is('new on 28 December', (await text('02')).answer, 'fresh');
const later = (await asked(['--offline', list, place['02']], { KNOWNFILE_TODAY: '2027-01-20' }));
is('a list of 23 days ago is called old', later.one.stale, true);
ok('and the terminal says it before the answer', /^\s*The list is old: it is from 28 December 2026\./.test((await run(['--offline', list, place['01']], { KNOWNFILE_TODAY: '2027-01-20' })).out));

for (const [day, exit, answer] of [['2027-01-11', 0, 'known'], ['2027-01-12', 4, 'known'], ['2027-12-28', 4, 'known']]) {
  const env = { KNOWNFILE_TODAY: day }, r = await asked(['--lang', 'en', '--offline', list, place['01']], env); is(`a known file on ${day}`, [r.exit, r.one.answer, r.one.text.includes('Our list is more than two weeks old. If somebody has reported the file since then, we do not know it.')], [exit, answer, exit === 4]);
  ok('the old list says what it may have missed', (await run(['--offline', list, place['01']], env)).out.includes('A file that was taken off since then still shows as known.')) }

// ---- files that cannot be read ----
is('no such file', (r => [r.exit, r.one.answer, r.one.text[0]])(await asked([join(lab, 'nothing.exe')])), [2, 'readerr', W.en.cmd.readmissing]);
mkdirSync(join(lab, 'Hello.app')); is('an opened Mac program', (r => [r.exit, r.one.answer])(await asked([join(lab, 'Hello.app')])), [2, 'appfolder']);

// ---- a folder ----
const folder = join(lab, 'folder'); mkdirSync(join(folder, 'deep/er'), { recursive: true });
for (const [n, to] of [['01', 'one.exe'], ['07', 'deep/two.exe'], ['17', 'deep/er/SomethingNobodyKnows-1.2.3.exe'], ['24', 'notes.txt'], ['20', 'invoice.pdf.exe'], ['01', '.hidden.exe']]) copyFileSync(place[n], join(folder, to));
if (!windows) symlinkSync(folder, join(folder, 'deep/round')); // a link back must not make it run for ever
const f = await asked(['--offline', list, folder]);
is('folder: the most urgent first', f.json.files.map(x => x.answer), ['withdrawn', 'disguised', 'unknown', 'known']);
is('folder: left out, exit code', [f.json.left_out, f.exit], [2, 5]);
ok('folder: a table', /Program files checked: 4/.test((await run(['--offline', list, folder])).out));
mkdirSync(join(lab, 'none')); ok('an empty folder', (await run([join(lab, 'none')])).out.includes(W.en.fold.none));

// ---- comparing, fingerprint ----
copyFileSync(place['01'], join(lab, 'again.exe'));
is('two equal downloads, without the list', (r => [r.exit, r.one.answer, r.one.text[0]])(await asked(['--compare', place['01'], join(lab, 'again.exe')])), [3, 'same', 'HelloTool-2.4.1-setup.exe and again.exe are the same, down to the last letter.']);
{ const twin = async n => { const to = join(lab, 'second', n); mkdirSync(to, { recursive: true }); const p = join(to, all.find(s => s.file.startsWith(n)).name); copyFileSync(place[n], p); return (r => [r.exit, r.one.answer, r.one.text.at(-1).startsWith('Both downloads are the same: ')])(await asked(['--lang', 'en', '--offline', list, '--compare', place[n], p])) };
  is('twice the same file with the right name and something else inside', await twin('12'), [4, 'nameclue', true]);
  is('twice the same file that was replaced', await twin('05'), [4, 'replaced', true]);
  is('twice the same file that was taken off', await twin('07'), [5, 'withdrawn', true]);
  is('twice the same known file', await twin('01'), [0, 'known', true]);
  is('twice the same file that nobody knows', (await twin('17')).slice(0, 2), [3, 'same']);
  ok('and that this proves little', (await run(['--lang', 'en', '--offline', list, '--compare', place['17'], join(lab, 'second/17', all.find(s => s.file === '17.bin').name)])).out.includes('Two downloads from the same place prove nothing'));
  is('one of two is taken off', (r => [r.exit, r.one.answer])(await asked(['--offline', list, '--compare', place['01'], place['07']])), [5, 'withdrawn']) }
is('two other downloads', (r => [r.exit, r.one.answer])(await asked(['--compare', place['01'], place['02']])), [4, 'diff']);
is('three to compare', (await run(['--compare', 'a', 'b', 'c'])).exit, 2);
is('one of the two is missing', (await run(['--compare', place['01'], 'missing.exe'])).exit, 2);
is('a typed fingerprint', (r => [r.exit, r.one.answer])(await asked(['--offline', list, '--fingerprint', 'SHA256:' + samples[0].hash.toUpperCase()])), [0, 'known']);
is('half a fingerprint', (r => [r.exit, r.err.trim()])(await run(['--fingerprint', 'abc'])), [2, W.en.fpBad.replace('{n}', '3')]);

// ---- arguments ----
for (const [args, exit] of [[['--help'], 0], [[], 2], [['--version'], 0], [['--nonsense'], 2], [['--lang', 'de', 'x'], 2], [['menu', 'add'], windows ? null : 2]]) if (exit !== null) is('exit code of ' + args.join(' '), (await run(args)).exit, exit);
ok('Arabic from the settings of the computer', windows || (await run(['--help'], { LANG: 'ar_SA.UTF-8' })).out.includes(W.ar.cmd.about));

// ---- the list and GitHub over the network ----
const seen = []; let github = {};
const server = createServer((q, a) => { seen.push(q.url);
  if (q.url.startsWith('/list/')) { const p = join(list, q.url.slice(6)); if (existsSync(p)) return a.end(readFileSync(p)); a.statusCode = 404; return a.end('not there') }
  if (q.url.startsWith('/round/')) { a.writeHead(302, { location: '/list/' + q.url.slice(7) }); return a.end() }
  if (q.url.startsWith('/big/')) { a.writeHead(200); return a.end(Buffer.alloc(3_500_000, 'x')) }
  const g = github[q.url]; if (!g) { a.statusCode = 404; return a.end('{}') } a.writeHead(g.status || 200, g.head || {}); a.end(g.raw ?? JSON.stringify(g.body)) });
await new Promise(r => server.listen(0, '127.0.0.1', r)); const at = `http://127.0.0.1:${server.address().port}/`, env = { KNOWNFILE_LIST: at + 'list/', KNOWNFILE_GITHUB: at + 'hub/' };
is('known, over the network', (await asked([place['01']], env)).one.answer, 'known');
is('only two pieces were asked for, and nothing about the file', seen.sort(), ['/list/now.json', '/list/p/7d5.txt']); seen.length = 0;
is('unknown, over the network', (await asked([place['17']], env)).one.answer, 'unknown');
ok('and the server learns neither name nor fingerprint', seen.length <= 4 && seen.every(u => /^\/list\/(now\.json|visitor\.tsv|[pn]\/[0-9a-f]{3}\.txt)$/.test(u)));
is('a piece is missing (404)', (await asked([place['28']], env)).one.answer, 'listfail');
is('no server at all', (r => [r.exit, r.one.answer])(await asked([place['01']])), [2, 'listfail']);
seen.length = 0; is('a redirect is no answer', (await asked([place['01']], { KNOWNFILE_LIST: at + 'round/' })).one.answer, 'listfail'); ok('and is not followed', seen.length && seen.every(u => u.startsWith('/round/')));
is('3.5 MB instead of a piece', (await asked([place['01']], { KNOWNFILE_LIST: at + 'big/' })).one.answer, 'listfail');
is('no plain http to other hosts', (await asked([place['01']], { KNOWNFILE_LIST: 'http://example.com/list/' })).one.answer, 'listfail');
const many = join(lab, 'many'); mkdirSync(many); for (let i = 0; i < 40; i++) writeFileSync(join(many, `t${i}.exe`), 'MZ ' + i); seen.length = 0;
const m = await asked([many], env); is('40 files at once', m.json.files.length, 40); is('the day of the list is fetched once', seen.filter(u => u === '/list/now.json').length, 1);

const mine = samples[16].hash, asset = (name, digest, n = 5) => ({ name, digest: digest && 'sha256:' + digest, download_count: n });
const project = { full_name: 'some/tool', created_at: '2019-05-14T00:00:00Z', stargazers_count: 1240, fork: false }, release = (tag, assets) => ({ tag_name: tag, published_at: '2026-12-01T09:00:00Z', draft: false, assets });
const answers = (p, r, page = 1) => ({ '/hub/repos/some/tool': { body: p }, [`/hub/repos/some/tool/releases?per_page=20&page=${page}`]: { body: r } });
const hub = (n, more = []) => asked(['--project', 'https://github.com/some/tool', ...more, place[n]], env);
github = answers(project, [release('v1.8', [asset('a.exe', 'a'.repeat(64))]), release('v1.7', [asset('b.exe', mine, 8310)])]); let g = await hub('17');
is('found on GitHub', [g.exit, g.one.answer, g.one.headline, g.one.text[0]], [0, 'project', 'This is the file that the project some/tool published', 'GitHub records exactly this file in version v1.7, published on 1 December 2026.']);
github = answers({ ...project, stargazers_count: 3 }, [release('v1.7', [asset('b.exe', mine)])]); ok('a little known project is called so', (await hub('17')).one.text.join().includes('young or little known'));
github = answers({ ...project, stargazers_count: 20, created_at: '2026-09-29T00:00:00Z' }, [{ ...release('v1.7', [asset('b.exe', mine, 3)]), published_at: '2026-12-27T09:00:00Z' }]); g = await hub('17'); is('a version of yesterday that nobody has fetched yet', [g.exit, g.one.text.join().includes('few people have fetched it so far')], [4, true]);
github = answers({ ...project, stargazers_count: 200 }, [release('v1.7', [asset('b.exe', mine, 8310)])]); is('a project that only the visitor has named is never "known"', (await hub('17')).exit, 4);
github = answers({ ...project, full_name: 'other/tool' }, [release('v1.7', [asset('b.exe', mine, 8310)])]); g = await hub('17'); is('GitHub leads to another project', [g.exit, g.one.text[1]], [4, 'You typed some/tool. GitHub leads to other/tool. Is that the project you meant?']);
github = answers(project, [release('v1.7', [asset('SomethingNobodyKnows-1.2.3.exe', 'b'.repeat(64)), asset('old.exe', null)])]); g = await hub('17');
is('not found on GitHub', [g.exit, g.one.answer, ...g.one.text], [4, 'noproject', 'We compared it with the files of its newest versions (files: 1, versions: 1). None is the same.', 'The project has a file with the same name, but it is another one.', 'Files there without a fingerprint at GitHub, because they are older than June 2025: 1. We cannot compare those.']);
github = answers(project, []); is('a project without files', (r => [r.exit, r.one.answer, r.one.github_error])(await hub('17')), [2, 'unknown', W.en.gerr.norel]);
github = {}; is('no such project', (await hub('17')).one.github_error, W.en.gerr.none);
github = { '/hub/repos/some/tool': { status: 403, head: { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': '1798480800' }, body: {} } }; is('too many questions', (await hub('17')).one.github_error, 'GitHub allows 60 questions an hour from one internet address. Try again after 18:00 UTC.');
github = answers(project, null); github['/hub/repos/some/tool'].raw = '<html>'; is('nonsense instead of an answer', (await hub('17')).one.answer, 'unknown');
is('not an address of a project', (r => [r.exit, r.one.github_error])(await asked(['--project', 'https://example.com/a/b', place['17']], env)), [2, W.en.gerr.notgh]);
const full = Array.from({ length: 20 }, (_, i) => release('v2.' + i, [asset(`x${i}.exe`, 'c'.repeat(64))]));
github = { ...answers(project, full), ...answers(project, [release('v0.9', [asset('b.exe', mine)])], 2) };
is('older versions only if asked', [(await hub('17')).one.answer, (await hub('17', ['--older'])).one.answer], ['noproject', 'project']);
seen.length = 0; github = answers(project, [release('v1', [asset('x.exe', samples[6].hash)])]);
is('GitHub cannot make "taken off the list" friendlier', (await hub('07')).one.answer, 'withdrawn'); ok('and is not even asked', !seen.some(u => u.startsWith('/hub/')));
server.close();

// ---- a large file: 1 GB of nothing, in a file that takes no space ----
if (!windows) { const big = join(lab, 'big.exe'); writeFileSync(big, 'MZ'); truncateSync(big, 1e9); const t = Date.now(); const r = await asked(['--offline', list, big]); is('1 GB has a fingerprint', r.one.sha256?.length, 64); console.log(`1 GB in ${((Date.now() - t) / 1000).toFixed(1)} s`) }

rmSync(lab, { recursive: true, force: true });
console.log(`${good} right, ${bad} wrong`); process.exit(bad ? 1 : 0);
