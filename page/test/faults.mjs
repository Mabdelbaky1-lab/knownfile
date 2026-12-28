// A test that has never failed proves little. This puts one mistake after the other into the page and wants the tests to fail each time.
//   node page/test/faults.mjs [chrome|edge|firefox]
import { spawnSync } from 'node:child_process';
import { FAULTS } from './run.mjs';
import { fileURLToPath } from 'node:url';
let unseen = 0;
for (const f of Object.keys(FAULTS)) {
  const r = spawnSync(process.execPath, [fileURLToPath(new URL('./run.mjs', import.meta.url)), process.argv[2] || 'chrome', '--fault', f], { encoding: 'utf8' });
  const bad = r.stdout.split('\n').filter(l => l.startsWith('BAD'));
  if (r.status !== 1 || !bad.length) { unseen++; console.log(`NOT SEEN: ${f} (code ${r.status}) ${r.stderr.trim().split('\n').pop()}`) } else console.log(`seen: ${f}\n      ${bad.length} failed, first: ${bad[0].slice(5, 170)}`);
}
console.log(unseen ? unseen + ' mistakes were not seen' : 'every mistake was seen'); process.exit(unseen ? 1 : 0);
