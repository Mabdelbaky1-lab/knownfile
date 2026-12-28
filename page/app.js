// The page itself: choosing files, drawing answers, both languages. Every text comes from words.js and words-page.js.
// Whatever comes out of a list, a link or a file name goes in as text, never as HTML.

const PUBLIC = 'https://mabdelbaky1-lab.github.io/knownfile/', REPO = 'https://github.com/Mabdelbaky1-lab/knownfile';
const $ = (s, r = document) => r.querySelector(s);
const store = { get(k) { try { return localStorage.getItem(k) } catch { return null } }, set(k, v) { try { localStorage.setItem(k, v) } catch { /* it is only a wish */ } } };
const asked = new URLSearchParams(location.search);
let lang = asked.get('lang') || store.get('kf-lang') || ((navigator.language || 'en').startsWith('ar') ? 'ar' : 'en');
if (!Object.hasOwn(W, lang)) lang = 'en';
const t = () => W[lang];
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches || asked.has('fast');
const wait = ms => new Promise(r => setTimeout(r, ms));

const plusDays = (d, n) => new Date(Date.parse(d + 'T12:00:00Z') + n * 864e5).toISOString().slice(0, 10);
// Signs that cannot be seen or that turn a name around become a mark. The core does the same.
const seen = s => String(s).replace(/[\u0000-\u001f\u007f-\u009f\u00ad\u061c\u200b\u200e\u200f\u2028-\u202e\u2060-\u2064\u2066-\u2069\u2800\u3164\ufeff\uffa0]/g, '\ufffd');
/** Program and version. "Python 3.14" and "3.14.11" give "Python 3.14.11". The command does the same (say.rs). */
const full = e => {
  if (!e.ver || e.name.endsWith(e.ver)) return e.name;
  const at = e.name.lastIndexOf(' '), last = e.name.slice(at + 1);
  return (at > 0 && /^[\d.]+$/.test(last) && e.ver.startsWith(last + '.') ? e.name.slice(0, at) : e.name) + ' ' + e.ver;
};
const day = d => { try { return new Intl.DateTimeFormat(lang === 'ar' ? 'ar-u-nu-latn-ca-gregory' : 'en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(d.length === 10 ? d + 'T12:00:00Z' : d)) } catch { return d } };
const num = n => new Intl.NumberFormat('en-US').format(n);
const today = () => { const d = new Date(); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10) };
const size = n => { let i = 0; while (n >= 1000 && i < 3) { n /= 1000; i++ } return (i ? n.toFixed(n < 10 ? 1 : 0) : n) + ' ' + t().bytes[i] };

// ---- building the page ----
function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === null || v === undefined || v === false) continue;
    if (k === 'class') e.className = v; else if (k.startsWith('on')) e.addEventListener(k.slice(2), v); else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat().filter(k => k !== null && k !== undefined && k !== false));
  return e;
}
const button = (cls, text, onclick, more = {}) => el('button', { type: 'button', class: cls, onclick, ...more }, text);
const outside = (href, text) => el('a', { href, target: '_blank', rel: 'noopener noreferrer' }, text);
const bdi = (s, dir) => el('bdi', { class: String(s).length <= 22 && 'nb', dir }, seen(s));   // short names stay in one piece
/** A file name always runs from left to right, so that its ending stands at the right end, also behind an Arabic name. */
const fileName = s => bdi(s, 'ltr'), FILE_FIELDS = ['file', 'a', 'b'];
/** A text with {fields} and ** strong ** as pieces of the page. */
function rich(text, vars = {}) {
  const out = []; let strong = null;
  for (const part of text.split(/(\*\*|\{\w+\})/)) {
    if (!part) continue;
    if (part === '**') { if (strong) { out.push(strong); strong = null } else strong = el('strong'); continue }
    const m = part.match(/^\{(\w+)\}$/), n = m ? (FILE_FIELDS.includes(m[1]) ? fileName : bdi)(vars[m[1]] ?? '') : part;
    if (strong) strong.append(n); else out.push(n);
  }
  return out;
}
const plain = (text, vars = {}, hold = s => s) => text.replace(/\*\*/g, '').replace(/\{(\w+)\}/g, (_, k) => hold(seen(vars[k] ?? '')));
const band = (hash, label, cls = '') => el('div', { class: 'band ' + cls }, el('span', { class: 'tag' }, label), el('div', { class: 'cloth' }, hash ? weave(hash) : null));
const steps = (list, v) => el('ol', { class: 'steps' }, list.map(s => el('li', {}, el('span', {}, rich(s, v)))));

// ---- the words of one answer ----
const family = e => e.src.startsWith('scoop') ? 'scoop' : e.src;
const TONE = { known: 'blue', project: 'blue', old: 'steel', part: 'steel', fresh: 'gold', replaced: 'gold', nameclue: 'gold', noproject: 'gold', diff: 'gold', withdrawn: 'red', disguised: 'red' };
const tone = a => a.tone || TONE[a.key] || 'grey';   // the core names the tone; the table is for buttons and links without a file
const stale = d => !!d && d < plusDays(today(), -2);

/** The label. Some answers have a closer one. */
const chip = a => { const c = t().chip; return ['known', 'old'].includes(a.key) && a.doubts ? c.doubt : a.key === 'script' && c[a.why] || c[a.key] };
/** What to say: h headline, go what to do in one line, b paragraphs, s steps, n note, limit. nameless: without the file's name. */
function say(a, nameless = !a.file || !a.file.name) {
  const w = t(), e = a.entry, k = a.key === 'script' && w[a.why] ? a.why : a.key, x = w[k] || {}, bare = nameless && w.bare[k], doubts = a.doubts || [];   // script: also "starter" and "macros"
  const o = { h: x.h, go: w.go[k], b: [], s: x.s ? [...x.s] : [], n: x.n || null, limit: null, vars: {} };
  const v = o.vars = { file: nameless ? '' : a.file.name };
  if (e) Object.assign(v, { p: full(e), name: e.name, host: e.host || e.id, list: w.list[family(e)] || e.src, day: e.day && day(e.day), sday: e.sday && day(e.sday), ver: e.ver, id: ['own', 'own-part'].includes(e.src) || !e.id ? e.name : e.id });
  if (k === 'known' || k === 'fresh') {
    o.h = w.known.h; o.s = [...(['own', 'github'].includes(e.src) ? w.own : w.known).s]; o.limit = w.limit;
    o.b = [e.src === 'own' ? w.own.b : e.src === 'github' ? w.github.b : k === 'fresh' || !e.day ? w.known.b0 : w.known.b];
    if (k === 'fresh') { o.b.push(w.fresh.b2); o.s.push(w.fresh.s); v.later = day(a.later) }
    for (const d of doubts) o.b.push(w.doubt[d]);
    for (const y of (a.also || []).slice(0, 3)) o.b.push([w.also, { p: full(y) }]);
  } else if (k === 'project' || k === 'noproject') {
    const g = a.g;
    Object.assign(v, { repo: g.repo, ver: g.tag, day: g.published && day(g.published), n: num(g.compared), r: num(g.versions), k: num(g.nodigest), typed: g.typed });
    o.b = [x.b]; if (g.renamed) o.b.push(w.project.renamed);
    if (k === 'project') { if (g.fork) o.b.push(x.fork); if (g.young) { o.b.push(x.young); o.go = w.go.young } if (g.new) { o.b.push(x.new); o.go = w.go.new } o.limit = x.limit } else { if (g.same) o.b.push(x.same); if (g.nodigest) o.b.push(x.nodig); if (g.source) { o.go = w.archive.go; o.b.push(x.source); o.s = [] } }
  } else {
    if (a.second) Object.assign(v, { a: a.file.name, b: a.second.name });
    if (a.app) { Object.assign(v, { name: a.app.name, signer: a.app.signer, seen: day(a.app.day), host: a.app.host }); if (!a.app.signer) { o.s = [...x.mac]; o.go = w.go.visitorMac } }   // no signer: a file for the Mac
    if (bare) o.h = bare.h;
    if (bare && k === 'visitor') o.s = o.s.slice(1);
    o.b = [bare ? bare.b : k === 'old' ? !e.sday ? x.b0 : doubts.includes('said') ? x.b1 : x.b : x.b];
    for (const d of doubts) o.b.push(w.doubt[d]);
    if (k === 'part') o.limit = w.limit;
    if (k === 'same') o.limit = x.limit;
    if (k === 'disguised' && e) o.b.push(x.known);
    if (k === 'unknown') { if (e) o.b.push([x.same, { p: full(e) }]); if (a.phone) o.b.push(x.phone); if (a.file.typed) o.go = w.go.typed; if (a.pick === 'o') { o.go = w.go.other; o.b[0] = w.elsewhere } }
  }
  if (doubts.length && k !== 'fresh' && k !== 'replaced') o.go = w.go[doubts[0]];
  if (a.twice) o.b.push([w.same.also, a.twice]);
  if (a.shared) {
    if (tone(a) !== 'red') o.go = w.shared.go;
    if (k !== 'withdrawn') { o.s = []; o.n = null }
    if (k === 'known' || k === 'fresh') { o.h = w.shared.known; if (e.src === 'own') o.b[0] = w.shared.own }
    if (k === 'replaced') o.b = [w.shared.replaced];
  }
  return o;
}
const words = (part, v, hold) => Array.isArray(part) ? plain(part[0], part[1], hold) : plain(part, v, hold);
const richPart = (part, v) => Array.isArray(part) ? rich(part[0], part[1]) : rich(part, v);

// ---- drawing one answer ----
let view = { kind: 'idle' }, folderView = null, pair = null;   // pair: null, or { first } while two downloads are compared
const loom = $('#loom'), out = $('#answer');

function bandsOf(a) {
  const w = t(), f = a.file, first = band(f && f.hash, a.shared ? w.shared.yours : w.yours);
  switch (a.key) {
    case 'known': case 'fresh': return [first, band(a.entry.hash, w.theirs[family(a.entry)] || w.theirs.example, 'join')];
    case 'part': return [band(f.part, w.yoursPart), band(a.entry.hash, w.theirsPart, 'join')];
    case 'old': case 'withdrawn': return [first, band(a.entry.hash, w.theirsWas, 'join')];
    case 'replaced': return [first, a.now ? band(a.now.hash, w.theirsNow, 'other') : null];
    case 'nameclue': return a.entry ? [first, band(a.entry.hash, w.theirs[family(a.entry)] || w.theirs.example, 'other')] : [];
    case 'visitor': return f && f.hash ? [first, band(null, w.theirsVisitor, 'bare')] : [];
    case 'unknown': return [first, band(null, w.theirsNone, 'bare')];
    case 'project': return [first, band(a.g.hash, w.theirsProject, 'join')];
    case 'noproject': return [first, band(a.g.same || null, a.g.same ? w.theirsProject : w.theirsNoProject, a.g.same ? 'other' : 'bare')];
    case 'same': case 'diff': return [band(f.hash, w.first), band(a.second.hash, w.second, a.key === 'same' ? 'join' : 'other')];
    default: return f && f.hash ? [first] : [];
  }
}
function signature() { const w = t().sig; return el('details', { class: 'more' }, el('summary', {}, w.h), el('p', {}, w.p), steps(w.s, {})) }
/** For whoever has already opened the file: what helps in any case. */
function openedPanel(head) { const w = t().opened; return el('details', { class: 'more opened' }, el('summary', {}, head), el('p', {}, w.p), steps(w.s, {})) }
const OPENED = ['withdrawn', 'disguised', 'nameclue', 'replaced', 'noproject', 'unknown', 'script', 'visitor', 'part', 'fresh', 'diff', 'listfail'];

async function copy(text, b) {
  const back = b.textContent;
  try { await navigator.clipboard.writeText(text) } catch { const x = el('textarea', { class: 'far' }); x.value = text; document.body.append(x); x.select(); document.execCommand('copy'); x.remove() }
  b.textContent = t().copied; setTimeout(() => { b.textContent = back }, 1600);
}
function details(a) {
  const w = t().det, f = a.file, rows = [], e = a.key === 'unknown' ? null : a.entry;
  if (!f || !f.hash) return null;
  const cp = button('small', t().copyFp, () => copy(f.hash, cp));
  rows.push([w.fp, el('span', { class: 'fp' }, el('code', { dir: 'ltr' }, f.hash.match(/.{1,8}/g).join(' ')), cp)]);
  if (f.size !== undefined) rows.push([w.size, f.size < 1000 ? size(f.size) : `${size(f.size)} (${num(f.size)})`]);
  if (f.ms !== undefined) rows.push([w.time, plain(w.sec, { n: f.ms < 10 ? '< 0.01' : (f.ms / 1000).toFixed(f.ms < 1000 ? 2 : 1) })]);
  if (e) {
    rows.push([w.cmp, a.key === 'part' ? w.cmpp : w.cmpv]);
    if (e.id) rows.push([w.entry, bdi(`${e.src}: ${e.id} ${e.ver}`)]);
    if (e.arch && e.arch !== 'mac') rows.push([w.kind, bdi(e.arch)]);
    if (e.url) rows.push(['', outside(e.url, w.open)]);
    if (!a.example) rows.push(['', outside(REPO + '/issues/new?template=wrong-entry.yml', t().wrong)]);
  }
  if (a.g) rows.push([w.cmp, w.cmpg]);
  return el('details', { class: 'more' }, el('summary', {}, w.h), el('dl', {}, rows.flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, v)])));
}

/** Why GitHub gave no answer, and from what time on it will again. */
function failed(g) {
  const at = new Date(g.reset ? g.reset * 1000 : Date.now() + 36e5);
  return { code: t().gerr[g.error] ? g.error : 'net', v: { time: new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(at) } };
}
function githubForm(a) {
  const w = t().ask, i = el('input', { id: 'repo', type: 'text', dir: 'ltr', placeholder: w.gp, autocomplete: 'off', autocapitalize: 'off', spellcheck: 'false', 'aria-describedby': 'repo-note repo-err' });
  i.value = a.repo || '';
  const err = el('p', { class: 'err', id: 'repo-err', role: 'alert' }, a.err ? rich(t().gerr[a.err.code], a.err.v) : ''), go = el('button', { class: 'main', type: 'submit' }, w.gb);
  const ask = async ev => {
    ev.preventDefault(); a.repo = i.value; a.err = null; err.textContent = ''; go.disabled = true; go.textContent = w.gbusy;
    const g = await askProject(a.repo, a.file);
    if (view.a !== a) return;   // the person went on in the meantime
    if (g.key) { view = { kind: 'answer', a: { ...g, shared: a.shared, example: a.example } }; return draw(true) }
    a.err = failed(g); err.replaceChildren(...rich(t().gerr[a.err.code], a.err.v)); go.disabled = false; go.textContent = t().ask.gb;
  };
  return [el('form', { class: 'line', onsubmit: ask }, el('label', { for: 'repo' }, w.gl), el('div', { class: 'row' }, i, go)), err, el('p', { class: 'hint', id: 'repo-note' }, w.gn)];
}
/** The place where it comes from changes what comes first: the line on top, the colour and the first reason. */
const mainTone = a => a.pick === 'o' ? 'gold' : tone(a);
function mood(a) {
  const o = say(a);
  out.className = 'answer ' + mainTone(a); $('#go').replaceChildren(...rich(o.go, o.vars)); $('.lead.why', out).replaceChildren(...richPart(o.b[0], o.vars));
}
function askPanel(a) {
  const w = t().ask, box = el('div', { class: 'askbody' });
  if (a.shared) return a.repo ? el('section', { class: 'ask' }, el('p', {}, rich(t().shared.gh, { repo: a.repo })), githubForm(a)) : null;
  const show = p => {
    a.pick = p; box.replaceChildren();
    for (const b of row.children) b.setAttribute('aria-pressed', String(b.dataset.p === p));
    if (p === 'g') box.append(...githubForm(a));
    if (p === 'w') box.append(steps(w.ws, {}), compareButton(a), signature());
    if (p === 'o') box.append(steps(w.os, {}));
  };
  const row = el('div', { class: 'picks', role: 'group', 'aria-label': w.h }, ['g', 'w', 'o'].map(p => button('', w[p], () => { show(p); mood(a) }, { 'data-p': p, 'aria-pressed': 'false' })));
  if (a.pick) show(a.pick);
  return el('section', { class: 'ask' }, el('h3', {}, w.h), row, box);
}
const compareButton = a => button('second', t().ask.cmp, () => startPair(a.file));
function olderButton(a) {
  const b = button('second', t().noproject.more, async () => {
    b.disabled = true;
    const g = await askOlder(a, a.file);
    if (view.a !== a) return;
    if (g.key) { view = { kind: 'answer', a: { ...g, shared: a.shared } }; return draw(true) }
    const e = failed(g); b.disabled = false; note(plain(t().gerr[e.code], e.v));
  });
  return b;
}

// ---- sharing ----
const base = /^https?:$/.test(location.protocol) ? location.origin + location.pathname : PUBLIC;
function answerPicture(a) {
  const w = t(), o = say({ ...a, shared: false }, true), hold = s => `\u2068${s}\u2069`;
  const v = { ...o.vars };
  return drawPicture({ tone: tone(a), hash: PLAIN_KINDS.includes(a.key) ? null : a.file.hash, chip: chip(a), head: plain(o.h, v, hold), go: plain(w.share.go[a.key] || o.go, v, hold), small: w.share.lim, on: plain(w.share.on, { day: day(today()) }), at: w.share.at, address: base.replace(/^https?:\/\/|\/$/g, ''), made: a.example ? w.exNote : '', rtl: lang === 'ar' });
}
function sharePanel(a, text) {
  const w = t().share, box = el('section', { class: 'share' }, el('h3', { tabindex: '-1' }, w.h)), acts = el('div', { class: 'acts' }), link = a.example ? '' : shareLink(a, base);
  box.append(el('p', { class: 'hint' }, a.example ? w.off : PLAIN_KINDS.includes(a.key) ? w.pk : w.p));
  const shot = el('div', { class: 'shot' }); box.append(shot, acts);
  if (link) { const b = button('main', w.link, () => copy(link, b), { 'data-link': link }); acts.append(b) }
  answerPicture(a).then(c => c.toBlob(blob => {
    if (!blob) return;
    c.setAttribute('role', 'img'); c.setAttribute('aria-label', w.alt); shot.replaceChildren(c);
    const file = new File([blob], 'knownfile-answer.png', { type: 'image/png' }), data = { files: [file], ...(link ? { url: link } : {}) };
    const save = button('second', w.pic, () => { const u = URL.createObjectURL(blob), l = el('a', { href: u, download: file.name }); document.body.append(l); l.click(); l.remove(); setTimeout(() => URL.revokeObjectURL(u), 60e3) });
    acts.insertBefore(save, last);
    if (matchMedia('(pointer: coarse)').matches && navigator.canShare && navigator.canShare(data)) acts.prepend(button('main', w.send, () => navigator.share(data).catch(() => {})));
  }));
  const last = button('plain', w.text, () => copy(text(), last)); acts.append(last);
  return box;
}

function drawAnswer(a, focus) {
  const w = t(), o = say(a), v = o.vars, f = a.file || {};
  out.className = 'answer ' + mainTone(a); out.hidden = false; loom.hidden = true;
  const h = el('h2', { tabindex: '-1', id: 'verdict', 'aria-describedby': 'go' }, rich(o.h, v)), doubts = a.doubts || [], worried = OPENED.includes(a.key) || doubts.includes('said');
  const text = () => { const o = say(a), v = o.vars; return plain(w.copyText, { h: plain(o.h, v), b: o.b.map(b => words(b, v)).join(' '), file: f.name || '', hash: f.hash || '', day: day(today()), limit: o.limit || '' }).replace(/\ufffd/g, '\n').trim() };
  const g = a.key === 'project' ? a.g : null, bands = bandsOf(a);
  const sharing = button('plain', w.share.b, () => { a.sharing = true; const p = sharePanel(a, text); sharing.replaceWith(p); $('h3', p).focus() });
  out.replaceChildren(...[
    a.shared && el('div', { class: 'sent' }, el('p', {}, el('strong', {}, w.shared.h), ' ', w.shared.p), button('main', w.shared.b, () => { reset(); $('#one').click() })),
    a.stale && el('p', { class: 'aged' }, rich(w.listold, { day: day(a.listday) })),
    el('div', { class: 'verdict' },
      el('p', { class: 'chips' }, el('span', { class: 'chip' }, chip(a)), a.example && el('span', { class: 'made' }, w.exNote), (f.typed || f.name) && !a.second && el('span', { class: 'fname' }, f.typed ? bdi(w.fpFile) : fileName(f.name))),
      h, el('p', { class: 'go', id: 'go', 'aria-live': 'polite' }, rich(o.go, v)),
      worried && !a.shared && button('jump', w.opened.h2, () => { const d = $('.opened', out); d.open = true; d.scrollIntoView({ block: 'start', behavior: calm ? 'auto' : 'smooth' }); $('summary', d).focus({ preventScroll: true }) })),
    a.key === 'unknown' && el('div', { class: 'words first' }, a.phone && el('p', { class: 'lead' }, w.unknown.phone), askPanel(a)),
    bands.length > 0 && el('div', { class: 'bands' + (calm || !focus ? '' : ' fresh') }, bands),
    el('div', { class: 'words' },
      a.key === 'listfail' && el('p', { class: 'acts' }, button('main', w.listfail.again, () => askAgain(a)), compareButton(a)),
      doubts.includes('behind') && el('p', { class: 'acts' }, button('main', w.listfail.again, () => askAgain(a))),
      o.b.filter(b => b !== w.unknown.phone).map((b, i) => el('p', { class: i ? 'lead' : 'lead why' }, richPart(b, v))),
      a.key === 'unknown' && SMALL && !a.example && el('p', { class: 'hint' }, rich(w.small, { n: num(LIST.now ? LIST.now.files : 0), day: day(SMALL.day) })),
      a.key === 'withdrawn' && /^https:/.test(a.entry.link) && !a.example && el('p', {}, outside(a.entry.link, rich(w.reportOf, { host: new URL(a.entry.link).hostname }))),
      doubts.includes('said') && /^https:/.test(a.entry.link) && el('p', {}, outside(a.entry.link, w.doubt.link)),
      g && el('dl', { class: 'tiles' }, [[w.project.since, g.created && day(g.created)], [w.project.stars, num(g.stars)], [w.project.down, num(g.downloads)]].map(([k, x]) => el('div', {}, el('dt', {}, k), el('dd', {}, x)))),
      a.key !== 'unknown' && o.s.length > 0 && el('section', {}, el('h3', {}, w.next), steps(o.s, v)),
      o.n && el('p', { class: 'aside' }, o.n),
      ['nameclue', 'replaced'].includes(a.key) && !a.shared && compareButton(a),
      a.key === 'noproject' && a.more && olderButton(a),
      a.sign && signature(),
      ['script', 'noprogram', 'nameclue', 'replaced'].includes(a.key) && !a.shared && el('details', { class: 'more', open: !!a.err }, el('summary', {}, w.ask.g), githubForm(a)),
      worried && openedPanel(w.opened.h2),
      o.limit && el('section', { class: 'limit' }, el('h3', {}, w.limitH), el('p', {}, o.limit)),
      details(a),
      el('div', { class: 'acts' },
        folderView && button('main', w.back, () => { view = folderView; draw(true) }),
        button(folderView ? 'plain' : 'main', w.again, reset),
        canShare(a) ? (a.sharing ? sharePanel(a, text) : sharing) : (() => { const b = button('plain', w.copy, () => copy(text, b)); return b })()))
  ].filter(Boolean));
  if (focus) { h.focus({ preventScroll: true }); toTop() }
}

// ---- drawing a folder ----
function drawFolder(f, focus) {
  const w = t(), list = [...f.list].sort((a, b) => (a.rank ?? 5) - (b.rank ?? 5) || a.file.name.localeCompare(b.file.name));
  const kinds = new Map(), failed = list.filter(a => a.key === 'listfail').length;
  for (const a of list) { const k = chip(a), s = kinds.get(k) || { n: 0, tone: tone(a) }; s.n++; kinds.set(k, s) }
  const n = c => list.filter(a => tone(a) === c && a.key !== 'listfail').length, worst = n('red') ? 'red' : n('gold') ? 'gold' : null;
  out.className = 'answer ' + (worst || 'grey'); out.hidden = false; loom.hidden = true;
  const h = el('h2', { tabindex: '-1', id: 'verdict' }, list.length ? rich(w.fold.h, { n: num(list.length) }) : w.fold.none), old = list.find(a => a.stale);
  out.replaceChildren(...[
    old && el('p', { class: 'aged' }, rich(w.listold, { day: day(old.listday) })),
    el('div', { class: 'verdict' }, f.example && el('p', { class: 'chips' }, el('span', { class: 'made' }, w.exNote)), h,
      worst && el('p', { class: 'go' }, rich(w.see[worst], { n: num(n(worst)) }))),
    el('div', { class: 'words wide' },
      failed > 0 && el('p', { class: 'lead' }, rich(w.see.fail, { n: num(failed) }), ' ', button('second', w.see.again, () => askFolderAgain(f))),
      el('p', { class: 'sum' }, [...kinds].map(([k, s]) => el('span', { class: 'count ' + s.tone }, el('b', {}, num(s.n)), ' ' + k))),
      f.stopped && el('p', { class: 'hint' }, w.fold.stop),
      el('ul', { class: 'files' }, list.map(a => { const o = say(a); return el('li', {}, button(tone(a), [el('span', { class: 'mini' }, a.file.hash ? weave(a.file.hash, 2) : null), el('span', { class: 'who' }, fileName(a.file.name), el('small', {}, rich(o.h, o.vars))), el('span', { class: 'chip' }, chip(a))], () => { folderView = f; view = { kind: 'answer', a }; draw(true) })) })),
      f.left > 0 && el('p', { class: 'hint' }, plain(w.fold.left, { k: num(f.left) })),
      n('red') + n('gold') > 0 && openedPanel(w.opened.h2),
      el('section', { class: 'limit' }, el('h3', {}, w.limitH), el('p', {}, w.limit)),
      el('div', { class: 'acts' }, button('main', w.again, reset)))
  ].filter(Boolean));
  if (focus) { h.focus({ preventScroll: true }); toTop() }
}

const toTop = () => { const y = (out.hidden ? loom : out).getBoundingClientRect().top; if (y < 0 || y > innerHeight * .3) scrollTo({ top: 0, behavior: calm ? 'auto' : 'smooth' }) };
function draw(focus) {
  const w = t(), answered = view.kind === 'answer' || view.kind === 'folder';
  document.body.classList.toggle('answered', answered);
  // An answer that says itself that the list is old or did not load needs no second line about it.
  $('#listnote').classList.toggle('told', answered && [view.a, ...(view.list || [])].some(a => a && (a.stale || a.key === 'listfail')));
  if (view.kind === 'answer') drawAnswer(view.a, focus);
  else if (view.kind === 'folder') { folderView = null; drawFolder(view, focus) }
  else {
    out.hidden = true; loom.hidden = false; loom.classList.toggle('waits', !!pair && view.kind !== 'busy');
    if (pair) { $('#pairhead').textContent = pair.first ? w.two.h2 : w.two.h; $('#pickpair').textContent = pair.first ? w.two.b2 : w.two.b1; $('#pairfirst').replaceChildren(...(pair.first ? rich(w.two.p, { file: pair.first.name }) : [])) }
  }
}
function reset() {
  if (location.hash.length > 1) try { history.replaceState(null, '', location.pathname + location.search) } catch { /* a page on the disk */ }
  view = { kind: 'idle' }; folderView = null; pair = null; draw(); loom.classList.remove('busy'); $('#pick').focus({ preventScroll: true }); toTop();
}

// ---- checking files ----
let shown = 0;
const isBusy = () => loom.classList.contains('busy');
function busy(name, i, n) {
  view = { kind: 'busy' }; draw(); loom.classList.add('busy');
  $('#busyname').replaceChildren(...rich(t().busy, { file: name })); $('#busysub').textContent = t().busySub; $('#busycount').textContent = n > 1 ? plain(t().busyOf, { i, n }) : '';
  shown = 0; $('#growing').replaceChildren(); progress(0);
}
function progress(at, peek) {
  loom.style.setProperty('--at', at); $('#bar').setAttribute('aria-valuenow', Math.round(at * 100));
  const now = performance.now();
  if (peek && now - shown > 400) { shown = now; $('#growing').replaceChildren(weave(peek)) }   // at most 2.5 changes a second: nothing may flash
}
async function read(file, i = 1, n = 1) {
  busy(file.name, i, n);
  const t0 = performance.now(), r = await finger.of(file, progress);
  if (r.hash && n === 1 && !calm) { $('#growing').replaceChildren(weave(r.hash)); progress(1); const left = 900 - (performance.now() - t0); if (left > 0) await wait(left) }
  $('#busysub').textContent = t().asking;
  return { name: file.name, size: file.size, hash: r.hash, head: r.head, blob: file, ms: r.ms, error: r.error, stopped: r.stopped };
}
/** What can be said before anything is read: an unfinished download, an empty file. */
async function before(file, folder = false) {
  const core = await CORE, f = { name: file.name, size: file.size };
  if (!core) return { key: 'nocore', file: f };
  const a = askCore(core, { do: 'before', name: file.name, size: file.size || 0, folder });
  return a.key ? { ...a, file: f } : null;
}
/** Reads one file and says what it is. Null if the person stopped. */
async function look(file, i, n, list = LIST) {
  const early = await before(file);
  if (early) return early;
  const f = await read(file, i, n);
  if (f.stopped) return null;
  return f.error ? { key: 'readerr', file: f } : list.decide(f);
}
function show(a) { loom.classList.remove('busy'); view = { kind: 'answer', a }; draw(true) }
async function checkOne(file) {
  if (isBusy()) return;
  folderView = null;
  if (pair) return checkPair([file]);
  const a = await look(file);
  if (a) show(a); else reset();
}

// Two downloads compared. This needs no list. But two copies of a bad file are the same too, so what the list says about the file comes first.
const SAYS_MORE = ['withdrawn', 'disguised', 'replaced', 'nameclue', 'known', 'fresh', 'old', 'part'];
function startPair(first) { pair = { first: first || null }; view = { kind: 'idle' }; draw(); $('#pickpair').focus({ preventScroll: true }); toTop() }
async function checkPair(files) {
  const reads = [];
  for (const f of files) {
    const early = await before(f), r = early ? null : await read(f);
    if (early || r.error) { pair = null; return show(early || { key: 'readerr', file: r }) }
    if (r.stopped) return reset();
    reads.push(r);
  }
  const first = pair.first || reads.shift(), second = reads[0];
  if (!second) { loom.classList.remove('busy'); return startPair(first) }
  pair = null;
  const same = first.hash === second.hash;
  for (const f of [first, second]) { const a = await LIST.decide(f); if (tone(a) === 'red' || (same && SAYS_MORE.includes(a.key))) return show(same ? { ...a, twice: { a: first.name, b: second.name } } : a) }
  show({ key: same ? 'same' : 'diff', file: first, second });
}

/** Is this file of a folder a program? Papers and pictures are left out, unless a program is inside. */
async function worth(f, core) {
  if (!f.size || /^\./.test(f.name)) return false;
  let head = ''; try { head = Array.from(new Uint8Array(await f.slice(0, 64).arrayBuffer()), b => b.toString(16).padStart(2, '0')).join('') } catch { /* then only the name counts */ }
  return !!askCore(core, { do: 'worth', name: f.name, head }).worth;
}
async function checkMany(files, example, list = LIST) {
  if (isBusy()) return;
  folderView = null; pair = null;
  const core = await CORE; if (!core) return show({ key: 'nocore', file: {} });
  busy(files[0] ? files[0].name : '', 1, 1);
  const go = [], done = []; let stopped = false, down = 0;
  for (const f of files) if (await worth(f, core)) go.push(f);
  for (const [i, f] of go.entries()) {
    const a = await look(f, i + 1, go.length, down > 1 ? noList : list);   // two misses in a row: the rest need not wait
    if (!a) { stopped = true; break }
    down = a.key === 'listfail' ? down + 1 : 0;
    done.push(example ? { ...a, example } : a);
  }
  loom.classList.remove('busy'); view = { kind: 'folder', list: done, left: files.length - go.length, stopped, example }; draw(true);
}
async function askAgain(a) { LIST.forget(); if (isBusy()) return; busy(a.file.name); $('#busysub').textContent = t().asking; await aboutList(); show(a.example ? { ...await EXLIST.decide(a.file), example: true } : { ...await LIST.decide(a.file), shared: a.shared, repo: a.repo }) }
async function askFolderAgain(f) {
  LIST.forget(); if (isBusy()) return; busy(''); $('#busysub').textContent = t().asking; await aboutList();
  for (const [i, a] of f.list.entries()) if (a.key === 'listfail') { f.list[i] = await LIST.decide(a.file); if (f.list[i].key === 'listfail') break }
  loom.classList.remove('busy'); view = f; draw(true);
}

// ---- what is dropped ----
function take(files) {
  files = [...files];
  if (pair && files.length && files.length <= 2 && !isBusy()) return checkPair(files.slice(0, pair.first ? 1 : 2));
  if (files.length === 1) checkOne(files[0]); else if (files.length) checkMany(files); else note(t().nofile);
}
let noteClock;
function note(s) { clearTimeout(noteClock); $('#note').textContent = s; noteClock = setTimeout(() => { $('#note').textContent = '' }, 7000) }
const MOST = 5000, DEEP = 12;
async function walkEntries(entries) {   // the older way to open a dropped folder
  const files = []; let apps = 0;
  const go = async (e, d) => {
    if (files.length > MOST || d > DEEP) return;
    if (e.isFile) { try { files.push(await new Promise((a, b) => e.file(a, b))) } catch { /* not readable */ } }
    else if (/\.app$/i.test(e.name)) apps++;
    else { const r = e.createReader(); for (;;) { const part = await new Promise((a, b) => r.readEntries(a, b)).catch(() => []); if (!part.length) break; for (const x of part) await go(x, d + 1) } }
  };
  for (const e of entries) await go(e, 0);
  return { files, apps };
}
async function walkHandles(handles) {   // the newer way: Chrome allows only this one for a page on the disk
  const files = []; let apps = 0;
  const go = async (h, d) => {
    if (!h || files.length > MOST || d > DEEP) return;
    if (h.kind === 'file') { try { files.push(await h.getFile()) } catch { /* not readable */ } } else if (/\.app$/i.test(h.name)) apps++; else for await (const x of h.values()) await go(x, d + 1);
  };
  for (const h of handles) try { await go(h, 0) } catch { /* not readable */ }
  return { files, apps };
}
async function dropped(dt) {
  if (isBusy()) return;
  const items = [...(dt.items || [])].filter(i => i.kind === 'file'), entries = items.map(i => i.webkitGetAsEntry && i.webkitGetAsEntry()).filter(Boolean), flat = [...dt.files];
  const later = items.map(i => i.getAsFileSystemHandle ? i.getAsFileSystemHandle().catch(() => null) : null);
  if (!entries.some(e => e.isDirectory)) return take(flat);
  let { files, apps } = await walkEntries(entries);
  if (!files.length && !apps) ({ files, apps } = await walkHandles(await Promise.all(later)));
  if (files.length) return checkMany(files);
  if (!apps) return note(t().nofile);
  show(await before({ name: entries[0].name, size: 0 }, true) || { key: 'appfolder', file: { name: entries[0].name } });
}

// ---- made-up files: they go the same way as real ones, but ask a made-up list inside the page ----
let EXLIST = null, EX = null;
/** The outside of a Windows program with nothing in it but a made-up signature part that ends with a note. */
function madeLoader(name, note) {
  const text = 'KnownFile example: a loader', b = new Uint8Array(640), v = new DataView(b.buffer), put = (at, s) => { for (let i = 0; i < s.length; i++) b[at + i] = s.charCodeAt(i) };
  put(0, 'MZ'); v.setUint32(60, 64, true); put(64, 'PE'); v.setUint16(88, 0x10b, true); v.setUint32(180, 16, true); v.setUint32(216, 512, true); v.setUint32(220, 128, true); put(320, text); put(512, note);
  return new File([b], name);
}
const made = (name, text) => new File([text], name);
async function examples() {
  if (EX) return EX;
  const d = today(), b = 'KnownFile example: ', notes = 'example-notes-3.2-setup.exe', player = 'example-player-1.4-setup.exe';
  const F = {
    known: made(notes, 'MZ ' + b + 'known'), fresh: made('example-notes-3.3-setup.exe', 'MZ ' + b + 'new'), old: made('example-notes-2.9-setup.exe', 'MZ ' + b + 'old'),
    replaced: made(player, 'MZ ' + b + 'replaced'), withdrawn: made('example-pdf-5.1-setup.exe', 'MZ ' + b + 'withdrawn'), nameclue: made(notes, 'MZ ' + b + 'same name, other content'),
    part: madeLoader('example-loader.exe', 'note for this visitor'),
    visitor: made('Firefox Installer.exe', 'MZ ' + b + 'made for a visitor'), unknown: made('small-tool-0.9.exe', 'MZ ' + b + 'on no list'), project: made('example-tool-1.7.zip', 'PK ' + b + 'on GitHub'),
    noproject: made('example-tool-1.7.zip', 'PK ' + b + 'not on GitHub'), disguised: made('invoice-2026.pdf.exe', 'MZ ' + b + 'in disguise'), noprogram: made('holiday-photo.jpg', b + 'a picture')
  };
  const table = [[F.known, '', '2026-10-05', '', 'Example Notes', '3.2'], [F.fresh, '', plusDays(d, -2), '', 'Example Notes', '3.3'], [F.old, 'old', '2025-03-11', '2025-06-02', 'Example Notes', '2.9'], [F.replaced, 'replaced', '2026-11-02', '2026-11-20', 'Example Player', '1.4'],
    [made(player, 'MZ ' + b + 'replaced, the new one'), '', '2026-11-20', '', 'Example Player', '1.4'], [F.withdrawn, 'withdrawn', '2026-11-22', '2026-11-26', 'Example PDF', '5.1']];
  // The made-up list has the same form as the real one and goes the same way through the core.
  const core = await CORE, files = { 'visitor.tsv': `#knownfile 1 visitor ${d} 1\nfirefox installer.exe\tMozilla Firefox\tMozilla Corporation\t2026-12-28\twww.firefox.com\n` }, put = {};
  files['now.json'] = JSON.stringify({ form: 1, day: d, earliest: d, name_signs: 3, fingerprints: table.length });
  for (const [f, state, on, off, name, ver] of table) {
    const h = (await finger.of(f)).hash; if (!h) return null;
    (put[`p/${h.slice(0, 3)}`] ||= []).push([h.slice(3, 32), state, on, off, 'example', name.replaceAll(' ', '.'), ver, '', 'example.com', name, '', f.name, state === 'withdrawn' ? 'https://example.com/report' : ''].join('\t'));
    if (!state) { const key = askCore(core, { do: 'tidy', name: f.name }).key; (put[`n/${key.slice(0, 3)}`] ||= []).push(`${key}\t${h.slice(0, 32)}`) }
  }
  const program = (await finger.of(new Blob([[0, 152], [156, 216], [224, 512]].map(([from, to]) => F.part.slice(from, to))))).hash;
  (put[`p/${program.slice(0, 3)}`] ||= []).push([program.slice(3, 32), '', '2026-12-01', '', 'own-part', '', '', '', 'example.com', 'Example Loader', '', F.part.name, ''].join('\t'));
  for (const [k, l] of Object.entries(put)) files[k + '.txt'] = `#knownfile 1 ${k.replace('p/', '')} ${d} ${l.length}\n` + l.sort().map(x => x + '\n').join('');
  EXLIST = makeList(fromInside({ day: d, files }));
  return EX = F;
}
async function runExample(k) {
  if (isBusy()) return;
  const F = await examples(); if (!F) return show({ key: 'nocore', file: {} });
  folderView = null; pair = null; scrollTo({ top: 0, behavior: calm ? 'auto' : 'smooth' });
  if (k === 'folder') return checkMany([F.known, F.fresh, F.old, F.withdrawn, F.unknown, F.visitor, F.disguised, F.noprogram, made('notes.txt', 'x')], true, EXLIST);
  const a = await look(F[k === 'listfail' ? 'known' : k], 1, 1, k === 'listfail' ? noList : EXLIST);
  if (!a) return reset();
  if (k === 'project' || k === 'noproject') Object.assign(a, { key: k, tone: TONE[k], g: { repo: 'example-maker/example-tool', created: '2019-05-14T00:00:00Z', stars: 1240, files: 48, compared: 48, versions: 12, nodigest: 0, downloads: 8310, tag: 'v1.7', published: '2026-12-01T09:00:00Z', hash: a.file.hash } });
  show({ ...a, example: true });
}

// ---- an answer that somebody sent ----
async function openLink() {
  const l = readLink(location.hash);
  if (!l || isBusy()) return;
  if (l.bad) return note(t().shared.bad);
  if (l.kind) return show({ ...(PLAIN_WHYS.includes(l.kind) ? { key: 'script', why: l.kind } : { key: l.kind }), file: {}, shared: true });
  busy(''); $('#busyname').textContent = t().asking; $('#busysub').textContent = '';
  const a = await LIST.decide({ hash: l.hash });
  show({ ...a, shared: true, repo: l.repo });
}

// ---- the list ----
const LIST = makeList(SMALL ? fromInside(SMALL) : fromAddress(/^https?:$/.test(location.protocol) ? 'list/v1/' : PUBLIC + 'list/v1/'));
let listTried = false;
async function aboutList() { await LIST.about(); listTried = true; listTexts() }
function listTexts() {
  const w = t(), n = LIST.now, line = $('#listnote');
  $('#listday').textContent = n ? plain(w.listday, { day: day(n.day), n: num(n.files) }) : '';
  $('#listp').replaceChildren(...(SMALL ? rich(w.small, { n: num(n ? n.files : 0), day: day(SMALL.day) }) : n ? rich(w.listP, { day: day(n.day), n: num(n.files) }) : [w.nolist]));
  const say = n ? [...(stale(n.day) ? [rich(w.listold, { day: day(n.day) })] : []), ...n.behind.map(([k, d]) => rich(w.listpart, { list: w.list[k], day: day(d) }))] : listTried ? [[w.nolist]] : [];
  line.hidden = !say.length; line.replaceChildren(...say.flatMap((s, i) => i ? [' ', ...s] : s));
  $('#listlog').href = REPO + (lang === 'ar' ? '/blob/main/README.ar.md#' + encodeURIComponent('كيف-تُصنع-القائمة') : '#how-the-list-is-made');
}

// ---- the rest of the page ----
const printOf = async s => { for (;;) { const r = await finger.of(new File([s || ' '], 'text')); if (!r.stopped) return r.hash || '' } };
function toy() {
  const w = t();
  printOf(w.toyV).then(async a => {
    const b = await printOf($('#toytext').value), same = a === b;
    if (!a || !b || w !== t()) return;
    $('#toya').replaceChildren(band(a, w.toyA)); $('#toyb').replaceChildren(band(b, w.toyB, same ? '' : 'other')); $('#toyb').className = same ? 'blue' : 'gold'; $('#toysay').textContent = same ? w.toySame : w.toyDiff;
  });
}
const root = document.documentElement;
const isDark = () => root.dataset.theme ? root.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
const themeText = () => { $('#theme').textContent = isDark() ? t().themeLight : t().themeDark };
function texts() {
  const w = t(), at = s => s.split('.').reduce((o, k) => o[k], w);
  root.lang = lang; root.dir = w.dir; document.title = w.title;
  for (const e of document.querySelectorAll('body [data-t]')) e.replaceChildren(...rich(at(e.dataset.t)));
  for (const e of document.querySelectorAll('[data-l]')) e.replaceChildren(...at(e.dataset.l).map(s => el('li', {}, s)));
  $('#lang').textContent = w.other; $('#lang').lang = w.otherLang;
  $('#exs').replaceChildren(...Object.keys(w.ex).map(k => button(tone({ key: k }), w.ex[k], () => runExample(k), { 'data-k': k })));
  $('#worried').replaceChildren(openedPanel(w.opened.h));
  $('#toytext').value = w.toyV; toy(); listTexts(); themeText(); if (view.kind !== 'busy') draw();
}

{ const th = asked.get('theme') || store.get('kf-theme'); if (th === 'dark' || th === 'light') root.dataset.theme = th }
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', themeText);
$('#theme').onclick = () => { root.dataset.theme = isDark() ? 'light' : 'dark'; store.set('kf-theme', root.dataset.theme); themeText() };
$('#lang').onclick = () => { lang = t().otherLang; store.set('kf-lang', lang); texts() };
$('#pick').onclick = () => $('#one').click();
$('#pickpair').onclick = () => $('#one').click();
$('#pickfolder').onclick = () => $('#many').click();
$('#two').onclick = () => startPair();
$('#nopair').onclick = reset;
$('#stop').onclick = () => finger.stop();
$('#one').onchange = e => { const f = [...e.target.files]; e.target.value = ''; if (f.length) take(f) };
$('#many').onchange = e => { const f = [...e.target.files]; e.target.value = ''; if (f.length) checkMany(f) };
let inside = 0;
const over = on => document.body.classList.toggle('over', on);
addEventListener('dragenter', e => { e.preventDefault(); inside++; over(true) });
addEventListener('dragleave', () => { if (--inside <= 0) { inside = 0; over(false) } });
addEventListener('dragover', e => e.preventDefault());
addEventListener('drop', e => { e.preventDefault(); inside = 0; over(false); if (e.dataTransfer) dropped(e.dataTransfer) });
addEventListener('hashchange', openLink);
addEventListener('online', () => { if (view.kind === 'answer' && view.a.key === 'listfail' && !view.a.example) askAgain(view.a); else if (!LIST.now) aboutList() });
$('#toytext').oninput = toy;
$('#fpform').onsubmit = async e => {
  e.preventDefault();
  const core = await CORE, err = $('#fperr'); if (!core) return show({ key: 'nocore', file: {} });
  const typed = askCore(core, { do: 'fingerprint', text: $('#fp').value });
  if (!typed.hash) { err.replaceChildren(...rich(t().fpBad, { n: typed.n ?? 0 })); return }
  err.textContent = ''; if (isBusy()) return;
  folderView = null; pair = null; busy(''); $('#busyname').textContent = t().asking; $('#busysub').textContent = '';
  show(await LIST.decide({ hash: typed.hash, typed: true }));
};
if (matchMedia('(pointer: coarse)').matches || !('webkitdirectory' in $('#many'))) root.classList.add('touch');
$('#edge').append(weave('9b697f65ecc2d9b0152f5ee96d72dde5')); $('#mark').append(weave('9b697f65ecc2d9b0152f5ee96d72dde5', 1));   // 7-Zip 26.06
texts(); aboutList(); openLink();
