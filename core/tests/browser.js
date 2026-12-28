// node core/tests/browser.js PAGE.html: writes a page that checks the module in the browser that opens it. The result stands in the page and in its title.
// Before: sh core/build.sh and cargo build --release --example ask
const fs = require('fs'), path = require('path'), { spawnSync } = require('child_process'), here = p => path.join(__dirname, '..', p);
const read = p => fs.readFileSync(here('../samples/' + p), 'utf8'), rows = read('expected.tsv').split('\n').filter(l => l && l[0] !== '#').map(l => l.split('\t'));
const list = {}; for (const d of ['p', 'n']) for (const f of fs.readdirSync(here('../samples/list/v1/' + d))) list[d + '/' + f] = read('list/v1/' + d + '/' + f);
for (const f of ['now.json', 'visitor.tsv']) list[f] = read('list/v1/' + f);
const files = rows.map(([f, name, key, hash]) => ({ name: JSON.parse(name), key, hash, bytes: fs.readFileSync(here('../samples/files/' + f)).toString('base64') }));
const questions = files.flatMap(f => [{ do: 'tidy', name: f.name + ' (1).exe' }, { do: 'cells', hash: f.hash }, { do: 'repo', text: 'github.com/a/' + f.name }]).map(q => JSON.stringify(q));
const answers = spawnSync(here('target/release/examples/ask'), { input: questions.join('\n') + '\n', encoding: 'utf8' }).stdout.trimEnd().split('\n');
const data = { list, files, questions, answers, simd: fs.readFileSync(here('dist/simd.wasm')).toString('base64'), plain: fs.readFileSync(here('dist/plain.wasm')).toString('base64') };
const run = async D => { const say = t => { document.title = t; document.body.textContent = t }, un = b => Uint8Array.from(atob(b), c => c.charCodeAt(0)); let n = 0; const wrong = [];
  try { for (const build of hasSimd() ? ['simd', 'plain'] : ['plain']) { const c = await openCore(un(D[build])); const same = (a, b, what) => { n++; if (a !== b) wrong.push(build + ' ' + what + ': ' + a) };
      for (const [i, q] of D.questions.entries()) same(c.raw(q), D.answers[i], q);
      for (const f of D.files) { const b = un(f.bytes); c.start(); c.add(b); same(c.end(), f.hash, 'fingerprint'); let a = c.ask({ do: 'before', name: f.name, size: b.length }), got = {}, last = false;
        while (!a.key) { a = c.ask({ do: 'decide', name: f.name, hash: f.hash, head: [...b.slice(0, 64)].map(x => x.toString(16).padStart(2, '0')).join(''), today: '2026-12-28', got, last }); last = last || !!a.again; for (const p of a.want || a.again || []) got[p] = p in D.list ? D.list[p] : null }
        same(a.key, f.key, f.name) }
      const big = new Uint8Array(1 << 20); c.start(); const t = performance.now(); for (let i = 0; i < 128; i++) c.add(big); same(c.end(), '254bcc3fc4f27172636df4bf32de9f107f620d559b20d760197e452b97453917', '128 MB of zeros'); say.time = (say.time || '') + ' ' + build + ' ' + Math.round(performance.now() - t) + ' ms' }
    say((wrong.length ? 'WRONG ' + wrong.slice(0, 5).join(' | ') : 'ALL RIGHT') + ' (' + n + ' checks; 128 MB:' + say.time + ')') } catch (e) { say('WRONG ' + e) } };
fs.writeFileSync(process.argv[2], `<!doctype html><meta charset="utf-8"><title>running</title><body>running<script>${fs.readFileSync(here('door.js'), 'utf8')}
(${run})(${JSON.stringify(data).replace(/</g, '\\u003c')})</script>`);
