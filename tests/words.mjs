// The words. Both languages have the same keys and the same {fields}, and nothing promises more than we can prove.
// node tests/words.mjs            looks at words.js, at the page's own words in page/words-page.js, and at every page for people (.md, .html)
// node tests/words.mjs OTHER.js   looks at another word file, for trying out the test itself
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const own = join(root, 'page/words-page.js'), source = readFileSync(process.argv[2] || join(root, 'words.js'), 'utf8') + (!process.argv[2] && existsSync(own) ? '\n' + readFileSync(own, 'utf8') : '');
const { W, MORE } = new Function(source + '\nreturn { W, MORE: typeof MORE === "undefined" ? null : MORE }')();
let bad = 0;
const say = s => { bad++; console.log('BAD', s) };
// The page's own words are laid over the common ones: the same key twice would push a text out of its place.
if (MORE) { const common = new Function(readFileSync(join(root, 'words.js'), 'utf8') + '\nreturn W')(); for (const k of Object.keys(MORE.en)) if (k in common.en && k !== 'title') say('the same key in words.js and page/words-page.js: ' + k) }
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

// The sentences that keep a person from opening a file. A test for keys and fields does not see when one of them says the opposite,
// so they stand here once more, word for word. Whoever changes one has to change it here too, and an Arabic reader should look at it.
const PINNED = {
  'withdrawn.h': ['Do not open this file', 'لا تفتح هذا الملف'],
  'withdrawn.s.0': ['Not opened yet? Delete it.', 'لم تفتحه بعد؟ احذفه.'],
  'disguised.h': ['This is a program that looks like something else', 'هذا برنامج يبدو كأنه شيء آخر'],
  'disguised.s.0': ['Do not open it.', 'لا تفتحه.'],
  'nameclue.h': ['The name fits {p}, but the file is another one', 'الاسم يطابق {p}، لكن الملف مختلف'],
  'nameclue.s.0': ['Do not open it yet.', 'لا تفتحه الآن.'],
  'replaced.h': ['The list now has another file for {p}', 'في القائمة الآن ملف آخر باسم {p}'],
  'replaced.s.0': ['Do not open it yet.', 'لا تفتحه الآن.'],
  'noproject.h': ['We did not find this file in {repo}', 'لم نجد هذا الملف في {repo}'],
  'noproject.s.0': ['Do not open it yet.', 'لا تفتحه الآن.'],
  'listfail.h': ['We could not open the list', 'لم نستطع فتح القائمة'],
  'unknown.h': ['We do not know this file', 'لا نعرف هذا الملف'],
  'ask.os.0': ['Do not open it.', 'لا تفتحه.'],
  'doubt.said': ['The change that took it off speaks of a harmful program. **Nobody here has read the report yet.**', 'يتحدث التغيير الذي حذفه من القائمة عن برنامج ضار. **لم يقرأ أحد منا البلاغ بعد.**'],
  'same.limit': ['Two downloads from the same place prove nothing: both can be the same bad file.', 'تنزيلان من المكان نفسه لا يثبتان شيئًا، فقد يكونان الملف الضار نفسه.'],
  limit: ['This tells you which file it is. It is no promise that the program does no harm. If the maker’s own server was broken into, the list may have recorded the bad file too.', 'تخبرك هذه النتيجة أي ملف لديك، ولا تضمن أن البرنامج لا يضر. فإذا اختُرق خادم الشركة نفسها، فربما سجّلت القائمة الملف الضار أيضًا.']
}, PINNED_PAGE = {   // the line on top
  'go.withdrawn': ['Delete it. If you have already opened it, follow the steps below.', 'احذفه. وإن كنت قد فتحته، فاتبع الخطوات في الأسفل.'],
  'go.disguised': ['Do not open it.', 'لا تفتحه.'],
  'go.nameclue': ['Do not open it yet. Download it again.', 'لا تفتحه الآن. نزّله من جديد.'],
  'go.replaced': ['Do not open it yet. Download it again.', 'لا تفتحه الآن. نزّله من جديد.'],
  'go.noproject': ['Do not open it yet. Download it again from the project.', 'لا تفتحه الآن. نزّله من جديد من صفحة المشروع.'],
  'go.listfail': ['Do not open it yet. Ask again in a moment.', 'لا تفتحه الآن. اسأل مرة أخرى بعد قليل.'],
  'go.other': ['Do not open it. Get it from the maker’s own site.', 'لا تفتحه. نزّله من موقع الشركة نفسها.'],
  'go.said': ['Do not open it yet. Read first why it was taken off.', 'لا تفتحه الآن. اقرأ أولًا سبب حذفه من القائمة.']
};
for (const [k, both] of Object.entries({ ...PINNED, ...('go.known' in en ? PINNED_PAGE : {}) })) for (const [i, l] of [en, ar].entries()) if (l[k] !== both[i]) say(`${k} (${i ? 'Arabic' : 'English'}) is no longer the sentence that stands in tests/words.mjs: ${l[k]}`);

// Pages for people. `code` and addresses are left out: a name of another project may hold such a word.
const pages = [], skip = new Set(['node_modules', 'target', 'dist', 'samples', '.git']);
(function walk(d) { for (const e of readdirSync(d, { withFileTypes: true })) if (e.isDirectory()) { if (!skip.has(e.name)) walk(join(d, e.name)) } else if (/\.(md|html)$/.test(e.name)) pages.push(join(d, e.name)) })(root);
if (!process.argv[2]) for (const p of pages) readFileSync(p, 'utf8').split('\n').forEach((l, i) => {
  if (l.length < 5000) look(`${p.slice(root.length + 1)}:${i + 1}`, l.replace(/`[^`]*`|<code[^>]*>.*?<\/code>|https?:\/\/\S+|\]\([^)]*\)/g, ' ')) });

console.log(`${Object.keys(en).length} texts in each language, ${process.argv[2] ? 0 : pages.length} pages, ${bad} problems`);
process.exit(bad ? 1 : 0);
