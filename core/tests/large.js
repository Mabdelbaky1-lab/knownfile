// node core/tests/large.js [gigabytes]: the module and Node on a made-up file above 4 GB.
const { createHash } = require('crypto'), fs = require('fs'), path = require('path'), { openCore } = require('../door.js');
(async () => { const GB = +process.argv[2] || 5, chunk = new Uint8Array(1 << 20).map((_, i) => i * 31 + (i >> 8)), end = Buffer.from('end');
  const h = createHash('sha256'), c = await openCore(fs.readFileSync(path.join(__dirname, '../dist/simd.wasm'))); c.start(); const t = performance.now();
  for (let i = 0; i < GB * 1024; i++) { h.update(chunk); c.add(chunk) } h.update(end); c.add(end); const a = h.digest('hex'), b = c.end();
  console.log(a, a === b ? 'same in the module' : 'WRONG ' + b, ((performance.now() - t) / 1000).toFixed(1) + ' s'); process.exit(a === b ? 0 : 1) })();
