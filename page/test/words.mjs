// The texts that only the page has, looked at with the same test as all the others: node page/test/words.mjs
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url)), root = join(here, '../..'), dir = mkdtempSync(join(tmpdir(), 'words-')), file = join(dir, 'words.js');
writeFileSync(file, readFileSync(join(root, 'words.js'), 'utf8') + '\n' + readFileSync(join(root, 'page/words-page.js'), 'utf8'));
const r = spawnSync(process.execPath, [join(root, 'tests/words.mjs'), file], { stdio: 'inherit' });
rmSync(dir, { recursive: true }); process.exit(r.status ?? 1);
