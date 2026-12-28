// node core/tests/module.js: the module for the page (both builds) against the same code in Rust and against what Node knows itself.
// Before: sh core/build.sh and cargo build --release --example ask
const fs = require('fs'), path = require('path'), assert = require('assert'), { createHash } = require('crypto'), { spawnSync } = require('child_process');
const { openCore, hasSimd } = require('../door.js'), here = p => path.join(__dirname, '..', p);
let seed = 1234567; const rnd = n => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n };
const sha = b => createHash('sha256').update(b).digest('hex');
const SIGNS = ['a', 'Z', '0', '9', '.', '.', ' ', '-', '_', '(', ')', '/', '\\', '"', '<', '\0', '\n', '\t', '\x7f', '\x85', '\xa0', 'é', 'İ', 'ß', 'Ж', 'ا', 'ة', '٣', 'ש', '漢', 'ไ', '\u200d', '\u202e', '\u2066', '\ufeff', '👩', '\ud800', '\u{10ffff}'];
const PARTS = ['.exe', '.pdf', '.EXE', '.tar.gz', ' (1)', ' (٢)', ' - Copy', ' - نسخة', 'setup', 'برنامج', 'x86_64', '365', '1.2', '.csv', '.bat'];
const oddName = () => { let s = ''; for (let i = rnd(9); i > 0; i--) s += rnd(2) ? SIGNS[rnd(SIGNS.length)] : PARTS[rnd(PARTS.length)]; return s };
// the rule for names once more, in another language
const cut = s => s.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');
const tidy = s => { s = s.replace(/[\0-\x1f\x7f-\x9f\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, '\ufffd').toWellFormed(); s = [...s].map(c => c.toLowerCase()).join(''); s = cut(s);
  const m = s.match(/^([^]*?)((?:\.tar(?=\.(?:gz|xz|bz2|zst|lz|lzma)$))?\.[a-z0-9]+)$/); if (!m) return s; let [, a, b] = m;
  for (;;) { const c = a.replace(/\p{White_Space}*\([0-9٠-٩۰-۹]+\)$/u, '').replace(/ - (copy|نسخة)$/, ''); if (c === a) break; a = c } return cut(a + b) };

(async () => {
  const real = fs.readFileSync(here('../samples/real/p/533.txt'), 'utf8'), sampleHash = '53366338d258b8538ec1e7c673655de7' + '0'.repeat(32);
  const questions = [];
  for (let i = 0; i < 30000; i++) { const name = oddName(), hash = (rnd(3) ? sampleHash : sha(name));
    let piece = real; if (rnd(2)) { const at = rnd(piece.length); piece = piece.slice(0, at) + SIGNS[rnd(SIGNS.length)] + piece.slice(at + rnd(3)) }
    questions.push([{ do: 'tidy', name }, { do: 'before', name, size: rnd(2), folder: !rnd(4) }, { do: 'worth', name, head: ['', '4d5a', '4d5a0000', '7f454c46', '2321', 'zz'][rnd(6)] },
      { do: 'repo', text: name }, { do: 'fingerprint', text: rnd(2) ? name : sha(name) + name }, { do: 'cells', hash: sha(name) },
      { do: 'decide', name, hash, head: '4d5a0000', today: '2026-12-28', last: !rnd(3), typed: !rnd(5), got: { 'now.json': null, ['p/' + hash.slice(0, 3) + '.txt']: piece } }][i % 7]) }
  // damaged questions too
  const lines = questions.map(q => JSON.stringify(q)); for (let i = 0; i < 10000; i++) { const s = lines[rnd(30000)], at = rnd(s.length); lines.push(s.slice(0, at) + '"{}[]:,\\u0 '[rnd(11)] + s.slice(at + rnd(3))) }
  const rust = spawnSync(here('target/release/examples/ask'), { input: lines.join('\n') + '\n', maxBuffer: 1 << 28, encoding: 'utf8' }).stdout.split('\n');
  assert.equal(rust.length, lines.length + 1);

  for (const build of ['simd', 'plain']) {
    const bytes = fs.readFileSync(here(`dist/${build}.wasm`)), c = await openCore(bytes);
    assert(hasSimd() && WebAssembly.validate(bytes)); assert.equal(WebAssembly.Module.imports(new WebAssembly.Module(bytes)).length, 0, 'asks for nothing from outside');
    // any size, cut anywhere
    for (let i = 0; i < 3000; i++) { const n = i < 300 ? i : rnd(5000), b = new Uint8Array(n).map(() => rnd(256)); c.start(); for (let at = 0; at < n;) { const k = 1 + rnd(200); c.add(b.subarray(at, at + k)); at += k; if (!rnd(9)) c.peek() } assert.equal(c.end(), sha(b), `${n} bytes`) }
    { const b = new Uint8Array(3 * 1048576 + 17).map((_, i) => i * 7); c.start(); c.add(b); assert.equal(c.end(), sha(b)); assert.equal(c.end(), sha(new Uint8Array())) }
    let good = 0, errors = 0;
    for (const [i, line] of lines.entries()) {
      const x = c.raw(line); assert.equal(x, rust[i], line); const a = JSON.parse(x); let q; try { q = JSON.parse(line) } catch { assert.deepEqual(a, { error: 'ask' }, 'not JSON: ' + line); errors++; continue }
      if (q && q.do === 'tidy' && typeof q.name === 'string') { assert.equal(a.tidy, tidy(q.name), JSON.stringify(q.name)); assert.equal(a.key, sha(Buffer.from(a.tidy)).slice(0, 16)); good++ }
    }
    assert(good > 4000 && errors > 1000);
    // the question does not disturb the fingerprint that is being worked out, and memory does not grow without end
    c.start(); c.add(new Uint8Array([97, 98])); const big = 'x'.repeat(3e6); for (let i = 0; i < 60; i++) c.ask({ do: 'tidy', name: big }); c.add(new Uint8Array([99])); assert.equal(c.end(), sha('abc')); assert(c.memory() < 60e6, 'memory ' + c.memory());
    // deep nesting, huge answers
    assert.equal(c.raw('['.repeat(5e6)), '{"error":"ask"}'); assert.equal(c.ask({ do: 'tidy', name: 'ok' }).tidy, 'ok');
    console.log(build, 'good:', lines.length, 'questions,', good, 'names against a second rule,', errors, 'that were no JSON; memory', (c.memory() / 1e6).toFixed(0), 'MB; module', bytes.length, 'bytes');
  }
})().catch(e => { console.error(e); process.exit(1) });
