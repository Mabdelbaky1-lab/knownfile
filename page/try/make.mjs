// Writes a small real list in the form of the daily one: node page/try/make.mjs OUT [DAY]
// entries.tsv holds 147 real entries of 28 December 2026, recorded in the trial. Used for dist/try.html and for tests.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url)), out = process.argv[2], day = process.argv[3] || '2026-12-28';
const sha = s => createHash('sha256').update(s).digest('hex');
const { openCore } = new Function(readFileSync(join(here, '../../core/door.js'), 'utf8') + '\nreturn { openCore }')(), core = await openCore(readFileSync(join(here, '../../core/dist/plain.wasm')));
const tidy = name => core.ask({ do: 'tidy', name }).tidy;
const rows = readFileSync(join(here, 'entries.tsv'), 'utf8').replace(/\n+$/, '').split('\n').map(l => l.split('\t'));
const p = {}, n = {}, newest = {};
for (const r of rows) (p[r[0].slice(0, 3)] ||= []).push([r[0].slice(3), ...r.slice(1)]);
for (const r of rows) if (!r[1] && r[11]) { const k = tidy(r[11]); if (!newest[k] || newest[k][2] < r[2]) newest[k] = r }
for (const [k, r] of Object.entries(newest)) { const h = sha(k).slice(0, 16); (n[h.slice(0, 3)] ||= []).push([h, r[0]]) }
let whole = createHash('sha256');
const write = (dir, all, id) => { mkdirSync(join(out, dir), { recursive: true }); for (const k of Object.keys(all).sort()) { const l = all[k].sort((a, b) => a[0] < b[0] ? -1 : 1), s = `#knownfile 1 ${id(k)} ${day} ${l.length}\n` + l.map(x => x.join('\t') + '\n').join(''); whole.update(s); writeFileSync(join(out, dir, k + '.txt'), s) } };
write('p', p, k => k); write('n', n, k => 'n/' + k);
const v = [['chromesetup.exe', 'Google Chrome', 'Google LLC', '2026-12-28', 'www.google.com'], ['dropboxinstaller.exe', 'Dropbox', 'Dropbox, Inc', '2026-12-28', 'www.dropbox.com'], ['firefox *.dmg', 'Mozilla Firefox', '', '2026-12-28', 'www.firefox.com'], ['firefox installer.exe', 'Mozilla Firefox', 'Mozilla Corporation', '2026-12-28', 'www.firefox.com'], ['firefox setup *.exe', 'Mozilla Firefox', 'Mozilla Corporation', '2026-12-28', 'www.firefox.com'], ['operasetup.exe', 'Opera', 'Opera Norway AS', '2026-12-28', 'www.opera.com']];
const vs = `#knownfile 1 visitor ${day} ${v.length}\n` + v.map(x => x.join('\t') + '\n').join(''); whole.update(vs); writeFileSync(join(out, 'visitor.tsv'), vs);
writeFileSync(join(out, 'now.json'), JSON.stringify({ form: 1, day, earliest: day, name_signs: 3, fingerprints: rows.length, lines: rows.length, names: Object.keys(newest).length, whole: whole.digest('hex') }, null, 1) + '\n');
// Every entry has to be found again, or the example would lie about what the page can do.
for (const r of rows) { const got = {}, hash = r[0].padEnd(64, '0'), path = `p/${r[0].slice(0, 3)}.txt`; for (const f of ['now.json', path]) got[f] = readFileSync(join(out, f), 'utf8');
  const a = core.ask({ do: 'decide', name: '', hash, typed: true, today: day, got }); if (!a.entry) throw new Error('not found again: ' + r.join(' ')) }
console.log(rows.length, 'entries,', Object.keys(p).length, 'pieces,', Object.keys(n).length, 'name pieces');
