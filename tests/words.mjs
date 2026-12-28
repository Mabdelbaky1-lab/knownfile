// The words. Both languages have the same keys and the same {fields}, and nothing promises more than we can prove.
// node tests/words.mjs            looks at words.js, at the page's own words in page/words-page.js, and at every page for people (.md, .html)
// node tests/words.mjs OTHER.js   looks at another word file, for trying out the test itself
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const own = join(root, 'page/words-page.js'), source = readFileSync(process.argv[2] || join(root, 'words.js'), 'utf8') + (!process.argv[2] && existsSync(own) ? '\n' + readFileSync(own, 'utf8') : '');
const { W } = new Function(source + '\nreturn { W }')();
let bad = 0;
const say = s => { bad++; console.log('BAD', s) };
const flat = (o, at = '', out = {}) => { for (const [k, v] of Object.entries(o)) typeof v === 'string' ? out[at + k] = v : flat(v, at + k + '.', out); return out };
const SAME = new Set(['dir', 'other', 'otherLang', 'ask.gp', 'list.github']);   // the same in both languages on purpose
const en = flat(W.en), ar = flat(W.ar);

for (const k of new Set([...Object.keys(en), ...Object.keys(ar)])) {
  if (!(k in en) || !(k in ar)) { say('only in one language: ' + k); continue }
  const fields = s => (s.match(/\{\w+\}/g) || []).sort().join();
  if (fields(en[k]) !== fields(ar[k])) say(`other fields: ${k}: ${fields(en[k])} / ${fields(ar[k])}`);
  for (const s of [en[k], ar[k]]) {
    if ((s.match(/\*\*/g) || []).length % 2) say('open **: ' + k);
    if (/[\u2013\u2014]/.test(s)) say('long dash: ' + k);
    if (/[<>]/.test(s)) say('looks like HTML: ' + k);
  }
  if (!/[\u0600-\u06ff]/.test(ar[k]) && !SAME.has(k)) say('not in Arabic: ' + k);
}

// Words that would be a promise, or an accusation. "Never" in SPEC chapter 1.
const never = /\b(safe|safely|safety|clean|virus-free|genuine|official|officially|certified|trusted|trustworthy|authentic|fake|malware|trojan|dangerous)\b/i;
const neverAr = /آمن|أمان|موثوق|رسمي|أصلي ?وآمن|مضمون|خطير|مزيف|مزوّ?ر|خبيث/;
const look = (where, s) => { const m = s.match(never) || s.match(neverAr); if (m) say(`${where}: the word "${m[0]}" in: ${s.trim().slice(0, 160)}`) };
for (const [k, v] of [...Object.entries(en), ...Object.entries(ar)]) look(k, v);
for (const l of [W.en, W.ar]) if (!l.unknown.b.startsWith(l === W.en ? '**That is not a warning.**' : '**هذا ليس تحذيرًا.**')) say('a miss has to begin with "That is not a warning"');

// Pages for people. `code` and addresses are left out: a name of another project may hold such a word.
const pages = [], skip = new Set(['node_modules', 'target', 'dist', 'samples', '.git']);
(function walk(d) { for (const e of readdirSync(d, { withFileTypes: true })) if (e.isDirectory()) { if (!skip.has(e.name)) walk(join(d, e.name)) } else if (/\.(md|html)$/.test(e.name)) pages.push(join(d, e.name)) })(root);
if (!process.argv[2]) for (const p of pages) readFileSync(p, 'utf8').split('\n').forEach((l, i) => {
  if (l.length < 5000) look(`${p.slice(root.length + 1)}:${i + 1}`, l.replace(/`[^`]*`|<code[^>]*>.*?<\/code>|https?:\/\/\S+|\]\([^)]*\)/g, ' ')) });

console.log(`${Object.keys(en).length} texts in each language, ${process.argv[2] ? 0 : pages.length} pages, ${bad} problems`);
process.exit(bad ? 1 : 0);
