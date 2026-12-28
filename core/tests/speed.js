// node core/tests/speed.js [megabytes]: how long the module needs, compared with Node's own calculation.
const { createHash } = require('crypto'), fs = require('fs'), path = require('path'), { openCore } = require('../door.js');
(async () => {
  const MB = +process.argv[2] || 1024, chunk = new Uint8Array(1 << 20); for (let i = 0; i < chunk.length; i++) chunk[i] = i * 31 + (i >> 8);
  const h = createHash('sha256'); let t = performance.now(); for (let i = 0; i < MB; i++) h.update(chunk); const right = h.digest('hex'); console.log('node', ((performance.now() - t) / 1000).toFixed(2), 's');
  for (const n of ['simd', 'plain']) { const c = await openCore(fs.readFileSync(path.join(__dirname, '../dist', n + '.wasm')));
    for (let k = 0; k < 2; k++) { c.start(); t = performance.now(); for (let i = 0; i < MB; i++) c.add(chunk); const e = c.end(); console.log(n, ((performance.now() - t) / 1000).toFixed(2), 's', e === right ? 'right' : 'WRONG') } }
})();
