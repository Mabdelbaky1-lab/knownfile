// The pages for people and the workflow files: links that lead somewhere, both languages complete, and publishing only behind its three locks.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..'), read = p => readFileSync(join(root, p), 'utf8');
let bad = 0, links = 0, writers = 0; const say = s => { bad++; console.log('BAD', s) };
const PROJECT = 'https://github.com/Mabdelbaky1-lab/knownfile/';
const pages = readdirSync(root).filter(f => f.endsWith('.md'));
const anchors = p => [...read(p).replace(/```[^]*?```/g, '').matchAll(/^#+ (.+)$/gm)].map(m => m[1].toLowerCase().replace(/`/g, '').replace(/[^\p{L}\p{N}\p{M} _-]/gu, '').replace(/ /g, '-'));

for (const p of pages) for (const m of read(p).matchAll(/\]\(([^)\s]+)\)|(?:src|href)="([^"]+)"/g)) {
  const to = m[1] || m[2]; links++;
  const form = to.startsWith(PROJECT + 'issues/new?template=') && to.split('=')[1];
  if (form && !existsSync(join(root, '.github/ISSUE_TEMPLATE', form))) say(`${p}: there is no form ${form}`);
  if (/^https:/.test(to)) continue;
  if (/^[a-z]+:/.test(to)) { say(`${p}: ${to} is not https`); continue }
  const [file, anchor] = to.split('#');
  if (file && !existsSync(join(root, normalize(file)))) { say(`${p}: ${file} is not there`); continue }
  if (anchor && !anchors(file || p).includes(decodeURIComponent(anchor))) say(`${p}: ${file || p} has no chapter #${anchor}`);
}

// English and Arabic tell the same: as many chapters, rows and commands, the same addresses, the same numbers.
const [en, ar] = ['README.md', 'README.ar.md'].map(read), count = (s, r) => (s.match(r) || []).length;
for (const [what, r] of [['chapters', /^## /gm], ['rows of tables', /^\|/gm], ['blocks of code', /^```/gm], ['pictures', /<img /g], ['numbered lines', /^\d+\. /gm], ['points', /^- /gm]]) if (count(en, r) !== count(ar.replace(/<!--[^]*?-->/, ''), r)) say(`README: ${count(en, r)} ${what} in English, ${count(ar.replace(/<!--[^]*?-->/, ''), r)} in Arabic`);
const web = s => [...new Set((s.match(/https:\/\/[^)\s"]+/g) || []).map(a => a.replace('?lang=ar', '').replace('-ar.yml', '.yml')))].sort().join('\n');
if (web(en) !== web(ar)) say('README: the two languages have other addresses');
for (const n of ['69 ', '85', '20 ', '30', '4,096', '32', '64']) if (!en.includes(n.trim()) || !ar.includes(n.trim())) say('README: the number ' + n + ' stands only in one language');
for (const [p, line] of [['README.md', 'AI tools helped in the process.'], ['README.ar.md', 'ساعدت أدوات الذكاء الاصطناعي في العمل.']]) if (count(read(p), new RegExp(line, 'g')) !== 1) say(p + ': the line about AI tools');

// The same version everywhere.
const version = /^version = "(.+)"/m.exec(read('cli/Cargo.toml'))[1];
if (!read('CHANGELOG.md').includes(`\n## ${version}\n`)) say('CHANGELOG.md has no chapter ' + version);

// Workflows: every step of others pinned to one commit, no secret keys, no rights by default. Whoever may write a release or a page stands behind all three locks.
const folder = '.github/workflows', flows = readdirSync(join(root, folder)).filter(f => /\.ya?ml$/.test(f));
for (const f of flows) { const s = read(join(folder, f));
  for (const m of s.matchAll(/uses: (\S+)/g)) if (!m[1].startsWith('./') && !/@[0-9a-f]{40}$/.test(m[1])) say(`${f}: ${m[1]} is not pinned to a commit`);
  if (/secrets\.(?!GITHUB_TOKEN)/.test(s)) say(f + ': uses a secret key');
  if (!/^permissions:/m.test(s)) say(f + ': says nothing about rights at the top');
  if (/pull_request_target/.test(s)) say(f + ': pull_request_target');
  // the rights can stand on lines of their own or in one line with braces; the two locks have to stand in the condition of the job itself
  for (const job of s.split(/^ {2}(?=[\w-]+:\s*(?:#.*)?$)/m).slice(1)) { if (!/\b(contents|pages|packages|id-token)\s*:\s*write\b|write-all/.test(job)) continue; writers++;
    const when = (/^ {4}if:.*(\n {6,}.*)*/m.exec(job) || [''])[0]; if (!(/github\.ref == 'refs\/heads\/main'/.test(when) && /vars\.\w+ == 'yes'/.test(when))) say(`${f}: a job may write without "only from main" and the switch: ${job.split('\n')[0]}`) } }
if (writers < 3) say(`only ${writers} jobs that may write were found: this test looks past them`);

console.log(`${pages.length} pages, ${links} links, ${flows.length} workflows, ${bad} problems`); process.exit(bad ? 1 : 0);
