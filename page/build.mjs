// Puts the page together. No tools of other people. core/build.sh has to run first.
//   node page/build.mjs                    dist/web (for the web, without the list) and dist/knownfile.html (one file for the disk)
//   node page/build.mjs --try LIST_FOLDER  also dist/try.html: one file with a small list inside, to try the page without the internet
import { readFileSync, writeFileSync, mkdirSync, rmSync, readdirSync, copyFileSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url)), root = join(here, '..'), dist = process.env.KNOWNFILE_DIST || join(root, 'dist');
const text = p => readFileSync(join(here, p), 'utf8'), bytes = p => readFileSync(join(here, p));
const sha = s => createHash('sha256').update(s).digest('base64');

const wordFiles = text('../words.js') + '\n' + text('words-page.js');
const { W, NAME } = new Function(wordFiles + '\nreturn { W, NAME }')();
const { patternCells } = new Function(text('weave.js') + '\nreturn { patternCells }')();
const REPO = /REPO = '([^']+)'/.exec(text('app.js'))[1], PUBLIC = /PUBLIC = '([^']+)'/.exec(text('app.js'))[1];

const AR = 'U+0600-06FF,U+0750-077F,U+08A0-08FF,U+FB50-FDFF,U+FE70-FEFF';
const FONTS = [['Kufi', 'reem-kufi-latin', '400 700', ''], ['Kufi Arabic', 'reem-kufi-arabic', '400 700', AR], ['Plex', 'IBMPlexSans-Regular-Latin1', '400', ''], ['Plex', 'IBMPlexSans-SemiBold-Latin1', '600', ''], ['Plex Arabic', 'IBMPlexSansArabic-Regular', '400', AR], ['Plex Arabic', 'IBMPlexSansArabic-SemiBold', '600', AR]];
const css = address => text('style.css').replace('/*FONTS*/', () => FONTS.map(([name, file, weight, range]) => `@font-face{font-family:'${name}';font-weight:${weight};font-display:swap;${range && `unicode-range:${range};`}src:url(${address(file + '.woff2')}) format('woff2')}`).join('\n'));
const PARTS = ['weave.js', '../core/door.js', 'door.js', 'finger.js', 'list.js', 'github.js', 'share.js', 'app.js'];
const script = (forms, small) => `'use strict';\nconst FORMS = ${JSON.stringify(forms)};\nconst SMALL = ${JSON.stringify(small).replace(/</g, '\\u003c')};\n${wordFiles}\n${PARTS.map(p => `// ---- ${p} ----\n` + text(p)).join('\n')}`;

const icon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="#fff" d="M0 0h16v16H0z"/>${[0, 1].map(k => `<path fill="${k ? '#5b9bdc' : '#2b3a9b'}" d="${patternCells('9b697f65ecc2d9b0152f5ee96d72dde5', 1).filter(c => c[3] === k).map(([x, y, w]) => `M${x} ${y}h${w}v1h${-w}z`).join('')}"/>`).join('')}</svg>`;
const escape = s => s.replace(/\*\*/g, '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

/** The page with its English texts already in place: readable before the script runs, and for search engines. */
function page({ policy, head, scripts }) {
  const at = s => s.split('.').reduce((o, k) => o[k], W.en);
  const out = text('page.html')
    .replace(/(<[^>]*\bdata-t="([\w.]+)"[^>]*>)(<\/)/g, (_, open, key, close) => open + escape(at(key)) + close)
    .replace(/(<ul data-l="(\w+)">)/g, (_, open, key) => open + at(key).map(s => `<li>${escape(s)}</li>`).join(''))
    .replace('/*POLICY*/', policy).replace('/*ABOUT*/', escape(W.en.about)).replace('/*NAME-EN*/', NAME.en).replace('/*NAME-AR*/', NAME.ar)
    .replace('/*NEEDJS*/', `${escape(W.en.needjs)} <span lang="ar" dir="rtl">${escape(W.ar.needjs)}</span>`).replaceAll('/*REPO*/', REPO)
    .replace('<!--HEAD-->', () => head).replace('<!--SCRIPTS-->', () => scripts);
  if (/\/\*[A-Z-]+\*\//.test(out.replace(/<(script|style)[^]*?<\/\1>/g, ''))) throw new Error('something was not filled in');
  return out;
}
const common = "default-src 'none'; base-uri 'none'; form-action 'none'; worker-src blob:";
const iconLink = `<link rel="icon" href="data:image/svg+xml;base64,${Buffer.from(icon).toString('base64')}">`;

function oneFile(name, small) {
  const js = script(['simd', 'plain'].map(m => 'b64:' + bytes(`../core/dist/${m}.wasm`).toString('base64')), small), style = css(f => 'data:font/woff2;base64,' + bytes('fonts/' + f).toString('base64'));
  if (/<\/script/i.test(js) || /<\/style/i.test(style)) throw new Error('a closing tag inside');
  const policy = `${common}; script-src 'sha256-${sha(js)}' 'wasm-unsafe-eval'; style-src 'sha256-${sha(style)}'; font-src data:; img-src data: blob:; connect-src ${small ? '' : PUBLIC + ' '}https://api.github.com`;
  const html = page({ policy, head: `${iconLink}\n<style>${style}</style>`, scripts: `<script>${js}</script>` });
  writeFileSync(join(dist, name), html); return html.length;
}
function web() {
  const to = join(dist, 'web'), put = (p, d) => writeFileSync(join(to, p), d), v = s => '?v=' + createHash('sha256').update(s).digest('hex').slice(0, 10);
  mkdirSync(join(to, 'fonts'), { recursive: true });
  for (const f of readdirSync(join(here, 'fonts'))) copyFileSync(join(here, 'fonts', f), join(to, 'fonts', f));
  for (const m of ['simd', 'plain']) copyFileSync(join(here, `../core/dist/${m}.wasm`), join(to, m + '.wasm'));
  const js = script(['simd', 'plain'].map(m => m + '.wasm' + v(bytes(`../core/dist/${m}.wasm`))), null), style = css(f => 'fonts/' + f);
  put('page.js', js); put('style.css', style);
  // card.png is the picture that other sites show beside a link to the page. It was drawn with drawPicture() of share.js.
  const card = existsSync(join(here, 'card.png')); if (card) copyFileSync(join(here, 'card.png'), join(to, 'card.png'));
  const meta = [['og:type', 'website'], ['og:url', PUBLIC], ['og:title', W.en.title], ['og:description', W.en.about], ['og:locale', 'en'], ['og:locale:alternate', 'ar'], ...(card ? [['og:image', PUBLIC + 'card.png'], ['og:image:width', '1200'], ['og:image:height', '630']] : [])].map(([k, c]) => `<meta property="${k}" content="${escape(c)}">`).join('\n');
  put('index.html', page({ policy: `${common}; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; font-src 'self'; img-src 'self' data: blob:; connect-src 'self' https://api.github.com`, head: `${iconLink}\n<link rel="canonical" href="${PUBLIC}">\n${meta}\n<link rel="stylesheet" href="style.css${v(style)}">`, scripts: `<script src="page.js${v(js)}"></script>` }));
}
/** A small list as one object: the day and the pieces that hold something. */
function smallList(folder) {
  const files = {}, now = readFileSync(join(folder, 'now.json'), 'utf8');
  files['now.json'] = now; files['visitor.tsv'] = readFileSync(join(folder, 'visitor.tsv'), 'utf8');
  for (const d of ['p', 'n']) for (const f of readdirSync(join(folder, d)).sort()) { const s = readFileSync(join(folder, d, f), 'utf8'); if (!/^#knownfile 1 \S+ \S+ 0\n$/.test(s)) files[`${d}/${f}`] = s }
  return { day: JSON.parse(now).day, files };
}

rmSync(dist, { recursive: true, force: true }); mkdirSync(dist, { recursive: true });
web();
const sizes = [['knownfile.html', oneFile('knownfile.html', null)]];
const at = process.argv.indexOf('--try'); if (at > 0) sizes.push(['try.html', oneFile('try.html', smallList(process.argv[at + 1]))]);
console.log('dist/web,', sizes.map(([n, s]) => `dist/${n} (${Math.round(s / 1000)} KB)`).join(', '));
