// The tests run inside the browser itself, in every browser the same: the page stands in a frame, the test uses it as a person does
// (chooses files, presses buttons, reads what is there) and reports to the server that started it. Nothing here asks the real GitHub.
const only = new URLSearchParams(location.search).get('only');
const F = document.getElementById('f'), LOG = document.getElementById('log'), results = [];
const nap = ms => new Promise(r => setTimeout(r, ms));
let win, doc, asked = [], github = null, stolen = 0;
const $ = s => doc.querySelector(s), txt = s => { const e = $(s); return e ? e.textContent.replace(/\s+/g, ' ').trim() : '' };
const must = (ok, why) => { if (!ok) throw new Error(why) };
const same = (a, b, why = '') => must(a === b, `${why} wanted ${JSON.stringify(b)}, got ${JSON.stringify(a)}`);
const until = async (f, why, ms = 8000) => { const end = Date.now() + ms; for (;;) { const r = f(); if (r) return r; if (Date.now() > end) throw new Error('waited in vain: ' + why); await nap(20) } };
const control = q => fetch('/control?' + q);

async function open(query = 'lang=en', { width = 1280, hash = '' } = {}) {
  F.style.width = width + 'px';
  const go = src => new Promise((r, no) => { F.onload = r; F.src = src; setTimeout(no, 15e3, new Error('did not load: ' + src)) });
  await go('about:blank'); await go(`/index.html?fast&${query}${hash}`);
  win = F.contentWindow; doc = F.contentDocument; asked = []; stolen = 0;
  const real = win.fetch.bind(win);
  win.fetch = (u, o) => { asked.push(String(u)); if (String(u).startsWith('https://api.github.com/')) { if (!github) return Promise.reject(new TypeError('no net')); const a = github(String(u)); return a === null ? Promise.reject(new TypeError('no net')) : Promise.resolve(new Response(JSON.stringify(a.body ?? a), { status: a.status || 200, headers: a.headers || {} })) } return real(u, o) };
  win.alert = () => { stolen++ };
  await until(() => txt('h1'), 'the page');
}
const file = (name, content) => new win.File([content], name);
function choose(files, field = '#one') { const d = new win.DataTransfer(); for (const f of files) d.items.add(f); const i = $(field); i.files = d.files; i.dispatchEvent(new win.Event('change', { bubbles: true })) }
const answered = () => until(() => !$('#answer').hidden && !$('#loom').classList.contains('busy') && $('#verdict'), 'an answer');
const KEYS = {};   // label on the page -> name of the answer
async function check(f) { choose([f]); await answered(); return KEYS[txt('#answer .chip')] || txt('#answer .chip') }
const press = s => { const b = typeof s === 'string' ? $(s) : s; must(b, 'no button ' + s); b.click(); return b };
const buttonWith = text => [...doc.querySelectorAll('button')].find(b => b.offsetParent && b.textContent.trim() === text);

let SAMPLES, PARTS, W;
const tests = {
  async 'the sample files get the answer in the table'() {
    await open();
    const wrong = [], closer = { '35.bin': 'doubt', '36.bin': 'doubt', '39.bin': 'starter', '40.bin': 'macros' };   // the same answer with words of its own
    for (const s of SAMPLES) {
      const key = await check(file(s.name, s.bytes));
      if (key !== (closer[s.file] || s.key)) wrong.push(`${s.file} ${s.name}: ${key}, not ${s.key}`);
      const h = txt('#answer code').replace(/ /g, ''); if (h && h !== s.hash) wrong.push(s.file + ': fingerprint ' + h);
      if (!['empty', 'unfinished'].includes(s.key) && !h) wrong.push(s.file + ': no fingerprint');
      press(buttonWith(W.en.again));
    }
    same(wrong.join('; '), '');
  },
  async 'one file, two programs: both names'() {
    await open(); const s = SAMPLES.find(x => x.file === '11.bin'); await check(file(s.name, s.bytes));
    must(/The same file is also on the list as /.test(txt('#answer')), 'the second name is missing');
  },
  async 'a file name is text and nothing in it runs'() {
    await open(); const s = SAMPLES.find(x => x.file === '27.bin'); await check(file(s.name, s.bytes));
    must(txt('.fname').includes('<img src=x onerror=alert(1)>.exe'), 'the name is not shown'); same(doc.querySelectorAll('img').length, 0, 'pictures'); same(stolen, 0, 'alerts');
    const b = SAMPLES.find(x => x.file === '22.bin'); press(buttonWith(W.en.again)); await check(file(b.name, b.bytes)); must(!/[\u202a-\u202e]/.test($('#answer').textContent) && $('#answer').textContent.includes('photo\ufffdgnp.exe'), 'the turning sign is not shown as a mark');
    press(buttonWith(W.en.again)); await check(file('برنامج 2.exe', 'MZ arabic name')); same(win.getComputedStyle($('.fname bdi')).direction, 'ltr', 'the ending of an Arabic name has to stand at the end');
  },
  async 'known: names the program, the list and the limit, and promises nothing'() {
    await open(); same(await check(file(SAMPLES[0].name, SAMPLES[0].bytes)), 'known');
    must(/^This is the same file as Hello Tool 2\.4\.1$/.test(txt('#verdict')), txt('#verdict')); must(txt('#answer').includes('It is no promise that the program does no harm'), 'no limit'); must(txt('.go').includes('SampleMaker.HelloTool') && txt('.lead').includes('entry SampleMaker.HelloTool'), txt('.go'));
  },
  async 'a disguise is said in red, also when a list knows the program inside'() {
    for (const [n, p] of [['31', 'Remote Help 9.6'], ['32', 'Remote Help 9.5'], ['33', 'Remote Help 9.7']]) { const s = SAMPLES.find(x => x.file === n + '.bin'); await open(); same(await check(file(s.name, s.bytes)), 'disguised', n); must($('#answer').className.includes('red'), 'colour'); same(txt('.go'), 'Do not open it.'); must(txt('#answer').includes(`Inside is ${p}, and`), 'does not say what is inside') }
    await open(); await check(file('RemoteHelp-9.6.exe', SAMPLES[30].bytes)); must($('#answer').className.includes('blue'), 'under its own name it is a known file');
  },
  async 'another maker with the same name, and a removal that nobody has read: gold, with the entry in the text'() {
    await open(); let s = SAMPLES.find(x => x.file === '35.bin'); same(await check(file(s.name, s.bytes)), 'doubt'); must($('#answer').className.includes('gold') && txt('.go') === W.en.go.maker, txt('.go')); must(txt('.lead').includes('entry stranger.Twin') && txt('#answer .words').includes('An older entry with the name Twin belongs to another maker.'), 'the entry');
    press(buttonWith(W.en.again)); s = SAMPLES.find(x => x.file === '36.bin'); same(await check(file(s.name, s.bytes)), 'doubt'); must($('#answer').className.includes('gold') && txt('#answer .words').includes('Nobody here has read the report yet'), 'the report'); must([...doc.querySelectorAll('#answer a')].some(x => x.href === 'https://example.com/change'), 'the change'); must(!txt('#answer').includes('harmless reasons'), 'says two things');
  },
  async 'where it came from changes the line on top: no "not a warning" above "do not open it"'() {
    for (const l of ['en', 'ar']) {
      const w = W[l]; await open('lang=' + l, { width: 390 }); const s = SAMPLES.find(x => x.file === '41.bin'); await check(file(s.name, s.bytes));
      must(txt('#answer .words.first').startsWith(w.unknown.phone), 'no word about phones'); same(txt('.go'), w.go.unknown); must($('#answer').className.includes('grey'), 'colour');
      press(buttonWith(w.ask.o)); same(txt('.go'), w.go.other); must($('#answer').className.includes('gold'), 'colour after the choice'); must(!$('#answer').textContent.includes(l === 'en' ? 'not a warning' : 'ليس تحذيرًا'), 'still says the opposite'); must(txt('.askbody').includes(w.ask.os[0]), 'the steps');
      press('#lang'); const x = W[l === 'en' ? 'ar' : 'en']; same(txt('.go'), x.go.other, 'after the change of language'); press('#lang');
      press(buttonWith(w.ask.w)); same(txt('.go'), w.go.unknown); must($('#answer').className.includes('grey'), 'colour after another choice');
    }
    await open(); await check(file(SAMPLES[16].name, SAMPLES[16].bytes)); must(!txt('#answer').includes(W.en.unknown.phone), 'a word about phones for a Windows program');
  },
  async 'right name or replaced: a way out, and the signature for files for Windows only'() {
    for (const n of ['05', '12']) { const s = SAMPLES.find(x => x.file === n + '.bin'); await open(); await check(file(s.name, s.bytes)); must(txt('#answer .steps').includes('The same file again from the maker’s own site?'), 'no way out ' + n); must(txt('#answer').includes('Digital Signatures'), 'no signature ' + n) }
    await open(); await check(file('Hello-3.1-arm64.dmg', 'changed')); same(KEYS[txt('#answer .chip')], 'nameclue'); must(!txt('#answer').includes('Digital Signatures'), 'Windows for a Mac file');
  },
  async 'a loader made for each visitor: the same program, never "the same file"'() {
    for (const [i, s] of PARTS.entries()) {
      await open(i ? 'lang=ar' : 'lang=en'); asked = []; choose([file(s.name, s.bytes)]); await answered(); const w = i ? W.ar : W.en;
      same(txt('#answer .chip'), w.chip.part); same(txt('#answer code').replace(/ /g, ''), s.hash); must(!/same file as|exactly/.test(txt('#answer .words')), 'says too much'); same(doc.querySelectorAll('#answer .band').length, 2, 'bands');
      same(asked.filter(u => !u.endsWith('now.json')).length, 2, 'questions: ' + asked); must(asked.some(u => u.endsWith(`/p/${s.part.slice(0, 3)}.txt`)), 'the second piece'); must(!buttonWith(w.share.b), 'a link for this answer would show another one');
    }
    await open(); const c = PARTS[0].bytes.slice(); c[4000] ^= 1; must((await check(file('VisitorLoader.exe', c))) !== 'part', 'one letter of the program changed');
  },
  async 'Firefox for the Mac and its full installer are changed for each visitor: no alarm'() {
    for (const [n, mac] of [['Firefox 162.0.2.dmg', true], ['Firefox Setup 162.0.2.exe', false]]) { await open(); same(await check(file(n, 'MZ Firefox')), 'visitor', n); same(txt('#answer').includes('Digital Signatures'), !mac, n + ': the signature in Windows'); same(txt('.go').includes('www.firefox.com'), mac, txt('.go')) }
  },
  async 'withdrawn: do not open, with the report as a link'() {
    await open(); const s = SAMPLES.find(x => x.key === 'withdrawn'); await check(file(s.name, s.bytes));
    same(txt('#verdict'), 'Do not open this file'); const a = [...doc.querySelectorAll('#answer .words a')].find(x => /report/.test(x.textContent)); must(a && a.href.startsWith('https://') && a.textContent.includes(new URL(a.href).hostname), 'no report'); must($('.opened'), 'no help for whoever opened it');
  },
  async 'a miss begins with "That is not a warning"'() {
    await open(); await check(file('SomethingNobodyKnows-1.2.3.exe', SAMPLES[16].bytes)); must(txt('.go').startsWith('That is not a warning'), txt('.go')); same(txt('#answer .ask h3'), 'Where did you get it?');
    must($('.ask').compareDocumentPosition($('.lead')) & 4, 'the question has to stand before the reasons');
  },
  async 'without the list: no answer, never "unknown"; the comparing still works; then it asks again'() {
    await open(); await control('list=off');
    try {
      same(await check(file('Unknown-9.9.9.exe', 'MZ something')), 'listfail'); must(!buttonWith(W.en.ask.g), 'asks the question of a miss');
      await open(); await until(() => !$('#listnote').hidden, 'the line that the list cannot be reached'); same(txt('#listnote'), W.en.nolist);
      press('#two'); choose([file('a.exe', 'MZ 1')]); await until(() => txt('#pairhead') === W.en.two.h2 && !$('#loom').classList.contains('busy'), 'the question for the second file'); must(txt('#pairfirst').includes('a.exe'), 'the first name'); choose([file('b.exe', 'MZ 1')]); await answered(); same(KEYS[txt('#answer .chip')], 'same');
      await open(); same(await check(file(SAMPLES[0].name, SAMPLES[0].bytes)), 'listfail');
    } finally { await control('list=on') }
    press(buttonWith(W.en.listfail.again)); await until(() => KEYS[txt('#answer .chip')] === 'known', 'the answer after asking again');
  },
  async 'a damaged piece is no answer, and is fetched anew when the person asks again'() {
    await open(); await control('cut=on'); try { same(await check(file(SAMPLES[0].name, SAMPLES[0].bytes)), 'listfail') } finally { await control('cut=off') }
    press(buttonWith(W.en.listfail.again)); await until(() => KEYS[txt('#answer .chip')] === 'known', 'the answer after asking again');
  },
  async 'without the list a disguised program is never waved through'() { await open(); await control('list=off'); try { must(['disguised', 'listfail'].includes(await check(file('paper.pdf', 'MZ x'))), 'the answer'); must(/Do not open it/.test(txt('.go')), txt('.go')) } finally { await control('list=on') } },
  async 'only the name piece is missing: still no "unknown"'() { await open(); await control('names=off'); try { same(await check(file('HelloTool-2.4.1-setup.exe', 'MZ else')), 'listfail') } finally { await control('names=on') } },
  async 'the day of the list is shown, and an old list says so above the answer'() {
    const ago = n => new Date(Date.now() - n * 864e5).toISOString().slice(0, 10);
    try {
      await control('day=' + ago(0)); await open(); await until(() => txt('#listday'), 'the day'); must($('#listnote').hidden, 'warns too early');
      await control('winget=' + ago(9)); await open(); await until(() => !$('#listnote').hidden, 'the line about one part'); same(txt('#listnote').replace(/ \d.*/, ''), 'The part of the list that comes from Microsoft’s public list winget is older than the rest: it is from'); await control('winget=');
      await control('day=' + ago(5)); await open(); await until(() => !$('#listnote').hidden, 'the line'); must(txt('#listnote').startsWith('The list is old'), txt('#listnote'));
      await check(file(SAMPLES[0].name, SAMPLES[0].bytes)); must(txt('#answer .aged').startsWith('The list is old'), 'not above the answer'); must(!$('#listnote').offsetParent, 'says it twice'); must($('#answer').className.includes('blue'), 'five days are not too old');
      must(txt('#answer .aged').includes('A file that was taken off since then still shows as known.'), 'what an old list does not say');
      for (const n of [15, 365]) { await control('day=' + ago(n)); await open(); same(await check(file(SAMPLES[9].name, SAMPLES[9].bytes)), 'doubt', n + ' days'); must($('#answer').className.includes('gold') && txt('#answer .words').includes('Our list is more than two weeks old.'), n + ' days') }
    } finally { await control('day=') }
  },
  async 'a piece from before the last report is asked for again, and never called known in blue'() {
    await control('behind=on'); try { await open(); await control('log=clear'); same(await check(file(SAMPLES[0].name, SAMPLES[0].bytes)), 'doubt'); must($('#answer').className.includes('gold') && txt('#answer .words').includes('is not the newest'), 'the reason'); same((await (await fetch('/control?log=get')).json()).filter(u => u.startsWith('/list/v1/p/')).length, 2, 'questions') } finally { await control('behind=off') }
    press(buttonWith(W.en.listfail.again)); await until(() => KEYS[txt('#answer .chip')] === 'known', 'the newest piece'); must($('#answer').className.includes('blue'), 'colour');
  },
  async 'the host sees pieces only: no fingerprint, no name'() {
    await control('log=clear'); await open(); asked = [];
    for (const i of [0, 11, 16]) { await check(file(SAMPLES[i].name, SAMPLES[i].bytes)); press(buttonWith(W.en.again)) }
    const log = (await (await fetch('/control?log=get')).json()).filter(u => u.startsWith('/list')); must(log.length >= 5, 'too few questions: ' + log.length);
    for (const u of [...log, ...asked]) { must(/^\/?list\/v1\/(now\.json|visitor\.tsv|[pn]\/[0-9a-f]{3}\.txt)$/.test(u), 'asked for ' + u) }
  },
  async 'the rule of the page stops the browser from sending anything elsewhere'() {
    await open(); let blocked = 0; doc.addEventListener('securitypolicyviolation', () => blocked++);
    same(await win.fetch(`http://127.0.0.1:${location.port}/elsewhere`).then(() => 'sent', () => 'stopped'), 'stopped'); await until(() => blocked, 'the rule');
  },
  async 'two downloads: same and different, and a bad one comes first'() {
    await open(); press('#two'); same(txt('#pairhead'), W.en.two.h); choose([file('x1.exe', 'MZ a'), file('x2.exe', 'MZ b')]); await answered(); same(KEYS[txt('#answer .chip')], 'diff'); must(txt('.lead').includes('x1.exe') && txt('.lead').includes('x2.exe'), 'the names'); same(doc.querySelectorAll('#answer .band').length, 2, 'bands');
    press(buttonWith(W.en.again)); must(!$('#loom').classList.contains('waits'), 'still comparing');
    const bad = SAMPLES.find(x => x.key === 'withdrawn'); press('#two'); choose([file('a.exe', bad.bytes), file('b.exe', bad.bytes)]); await answered(); same(KEYS[txt('#answer .chip')], 'withdrawn');
    for (const [n, key, tone] of [['12', 'nameclue', 'gold'], ['05', 'replaced', 'gold'], ['01', 'known', 'blue'], ['17', 'same', 'grey']]) { const s = SAMPLES.find(x => x.file === n + '.bin'); press(buttonWith(W.en.again)); press('#two'); choose([file(s.name, s.bytes), file(s.name.replace('.exe', ' (1).exe'), s.bytes)]); await answered(); same(KEYS[txt('#answer .chip')], key, 'twice ' + n); must($('#answer').className.includes(tone), 'colour of twice ' + n); must(txt('#answer .words').includes(key === 'same' ? 'Two downloads from the same place prove nothing' : 'Both downloads are the same: '), 'twice ' + n) }
    press(buttonWith(W.en.again)); press('#two'); press('#nopair'); same(await check(file(SAMPLES[0].name, SAMPLES[0].bytes)), 'known', 'after Cancel');
  },
  async 'a whole folder: the worst first, papers left out, a detail and back'() {
    await open(); const pick = ['01', '04', '07', '12', '17', '20', '21', '24', '28'].map(n => SAMPLES.find(s => s.file === n + '.bin')); choose(pick.map(s => file(s.name, s.bytes)), '#many'); await answered();
    must(txt('#verdict').endsWith(': 8'), txt('#verdict')); const rows = [...doc.querySelectorAll('.files li')]; same(rows.length, 8, 'rows'); same(KEYS[rows[0].querySelector('.chip').textContent], 'withdrawn', 'first'); same(txt('.go'), 'Do not open the files marked in red: 3.'); must(txt('#answer').includes('The list could not be read for some files: 1.'), 'the missing piece is not named');
    rows[0].querySelector('button').click(); await until(() => txt('#verdict') === 'Do not open this file', 'the detail'); press(buttonWith(W.en.back)); same(doc.querySelectorAll('.files li').length, 8, 'back');
  },
  async 'GitHub: found, same name, older versions, and every way without an answer'() {
    const body = 'MZ tool of a project', hash = [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(body)))].map(x => x.toString(16).padStart(2, '0')).join('');
    const project = { full_name: 'maker/tool', created_at: '2019-05-14T00:00:00Z', stargazers_count: 1240, fork: false }, version = (d, n = 'tool-1.7.exe') => ({ tag_name: 'v1.7', published_at: '2026-12-01T09:00:00Z', assets: [{ name: n, digest: d && 'sha256:' + d, download_count: 12 }] });
    const ask = async (typed, g, f = file('tool-1.7.exe', body)) => { await open(); github = g; await check(f); press(buttonWith(W.en.ask.g)); same(asked.filter(u => u.includes('github')).length, 0, 'asked before the button'); $('#repo').value = typed; press(buttonWith(W.en.ask.gb)); await until(() => txt('#repo-err') || KEYS[txt('#answer .chip')] !== 'unknown', 'GitHub'); return txt('#repo-err') || KEYS[txt('#answer .chip')] };
    const g = (p, v) => u => u.includes('/releases') ? v(u) : p;
    try {
      same(await ask('https://github.com/maker/tool/releases/tag/v1.7', g(project, () => [version(hash)])), 'project'); must(txt('#verdict').includes('maker/tool') && txt('.tiles').includes('1,240'), 'the numbers'); must($('#answer').className.includes('blue'), 'colour');
      same(asked.filter(u => u.includes('github')).join(' '), 'https://api.github.com/repos/maker/tool https://api.github.com/repos/maker/tool/releases?per_page=20&page=1', 'questions');
      await ask('maker/tool', g({ ...project, stargazers_count: 200 }, () => [version(hash)])); must($('#answer').className.includes('steel'), 'a project that only the visitor has named');
      await ask('maker/tool', g({ ...project, full_name: 'new/home' }, () => [version(hash)])); must(!$('#answer').className.includes('blue') && txt('#answer').includes('You typed maker/tool. GitHub leads to new/home.'), 'another name');
      await ask('maker/tool', g(project, () => [{ ...version(hash), published_at: new Date(Date.now() - 864e5).toISOString() }])); must($('#answer').className.includes('gold') && txt('#answer').includes('few people have fetched it so far'), 'a version of yesterday');
      await ask('maker/tool', g({ ...project, stargazers_count: 3 }, () => [version(hash)])); must($('#answer').className.includes('gold') && txt('#answer').includes('young or little known'), 'a young project');
      same(await ask('maker/tool', g(project, () => [version(hash.slice(0, 63) + (hash[63] === '0' ? '1' : '0'))])), 'noproject', 'one sign differs'); must(txt('#answer').includes('a file with the same name'), 'same name');
      await ask('maker/tool', g(project, () => [version(null)])); must(txt('#answer').includes('Files there without a fingerprint at GitHub, because they are older than June 2025: 1.'), 'without fingerprint');
      same(await ask('maker/tool', g(project, u => u.endsWith('&page=2') ? [version(hash)] : Array(20).fill(version('0'.repeat(64), 'other.exe')))), 'noproject'); press(buttonWith(W.en.noproject.more)); await until(() => KEYS[txt('#answer .chip')] === 'project', 'the older version');
      await open(); github = g(project, () => [version(hash, 'SHA256SUMS.txt')]); await check(file('SHA256SUMS.txt', body)); same(KEYS[txt('#answer .chip')], 'noprogram'); [...doc.querySelectorAll('summary')].find(x => x.textContent === W.en.ask.g).click(); $('#repo').value = 'maker/tool'; press(buttonWith(W.en.ask.gb)); await until(() => KEYS[txt('#answer .chip')] === 'project', 'a file that is no program');
      same(await ask('not an address', g(project, () => [])), W.en.gerr.notgh); same(await ask('maker/tool', () => ({ status: 404, body: {} })), W.en.gerr.none); same(await ask('maker/tool', g(project, () => [])), W.en.gerr.norel);
      must((await ask('maker/tool', () => ({ status: 403, body: {}, headers: { 'x-ratelimit-reset': '1798476000' } }))).startsWith('GitHub allows 60 questions an hour'), 'the limit'); same(await ask('maker/tool', () => null), W.en.gerr.net);
    } finally { github = null }
  },
  async 'sharing: the link holds no name, opens the same answer, and asks the list anew'() {
    for (const [n, key] of [['01', 'known'], ['07', 'withdrawn'], ['17', 'unknown'], ['12', 'nameclue'], ['20', 'disguised'], ['19', 'visitor'], ['23', 'script'], ['39', 'starter'], ['40', 'macros'], ['31', 'disguised']]) {
      const s = SAMPLES.find(x => x.file === n + '.bin'); await open(); await check(file(s.name, s.bytes)); press(buttonWith(W.en.share.b)); const canvas = await until(() => $('.shot canvas'), 'the picture'); same(canvas.width + 'x' + canvas.height, '1200x630');
      const link = $('[data-link]').dataset.link, stem = s.name.replace(/[-.].*/, '').toLowerCase(); must(!decodeURIComponent(link).toLowerCase().includes(stem), 'the name is in the link: ' + link); must(!link.includes('known='), link);
      await open('lang=ar', { hash: link.slice(link.indexOf('#')) }); await answered(); same(txt('#answer .chip'), W.ar.chip[key], 'the opened link'); must(txt('.sent').includes(W.ar.shared.h), 'it does not say that it is about another file'); must(!txt('#answer').toLowerCase().includes(stem) || key === 'known' || key === 'withdrawn', 'the name came along');
    }
  },
  async 'a made-up link cannot praise a file'() {
    for (const h of ['#kind=known', '#kind=project', '#kind=same', '#file=abc', '#file=' + '0'.repeat(63) + 'g']) { await open('lang=en', { hash: h }); await until(() => txt('#note'), 'a word about ' + h); must($('#answer').hidden, 'an answer for ' + h) }
    await open('lang=en', { hash: '#file=' + 'ab'.repeat(32) + '&kind=known&project=<b>x</b>/y' }); await nap(300); must($('#answer').hidden || KEYS[txt('#answer .chip')] === 'unknown', 'praise');
  },
  async 'a typed fingerprint'() {
    await open(); $('#fp').value = 'SHA256: ' + SAMPLES[0].hash.toUpperCase(); $('#fpform').requestSubmit(); await answered(); same(KEYS[txt('#answer .chip')], 'known'); press(buttonWith(W.en.again)); $('#fp').value = '123'; $('#fpform').requestSubmit(); await until(() => txt('#fperr').includes('3'), 'a word about the length');
  },
  async 'every example shows its answer, in both languages'() {
    for (const l of ['en', 'ar']) { await open('lang=' + l); same(doc.documentElement.dir, W[l].dir); for (const k of Object.keys(W[l].ex)) { press(`[data-k=${k}]`); await until(() => $('#answer').hidden || $('#loom').classList.contains('busy'), 'the start', 300).catch(() => 0); await answered(); if (k === 'folder') same(doc.querySelectorAll('.files li').length, 7, 'files'); else same(txt('#answer .chip'), W[l].chip[k], k); must(txt('.made'), 'not marked as made up'); same($('#answer').textContent.match(/\{\w+\}|\*\*|undefined|NaN/), null, k); press(buttonWith(W[l].again)) } }
  },
  async 'changing the language keeps the answer'() { await open(); await check(file(SAMPLES[0].name, SAMPLES[0].bytes)); press('#lang'); same(txt('#answer .chip'), W.ar.chip.known); same(doc.documentElement.dir, 'rtl'); press('#lang') },
  async 'nothing is wider than the screen, and every text has enough contrast'() {
    const wrong = [];
    for (const l of ['en', 'ar']) for (const theme of ['light', 'dark']) for (const width of [320, 390, 768, 1440]) {
      await open(`lang=${l}&theme=${theme}`, { width }); const where = `${l} ${theme} ${width}`;
      const lookAt = what => { const d = doc.documentElement; if (d.scrollWidth > width) wrong.push(`${where} ${what}: ${d.scrollWidth} wide`); for (const e of doc.querySelectorAll('main *,header *,footer *')) { if (!e.offsetParent || e.closest('svg,.cloth,.edge,.shot,.far,#mark')) continue; const b = e.getBoundingClientRect(); if (b.width > 1 && (b.left < -1 || b.right > width + 1)) { wrong.push(`${where} ${what}: ${e.tagName} ${e.className} sticks out`); break } }
        for (const c of contrast()) wrong.push(`${where} ${what}: ${c}`) };
      lookAt('start');
      for (const k of width === 320 || (width === 1440 && l === 'en') ? ['known', 'fresh', 'old', 'withdrawn', 'nameclue', 'visitor', 'part', 'unknown', 'project', 'noproject', 'disguised', 'folder', 'listfail'] : ['unknown', 'withdrawn', 'folder']) { press(`[data-k=${k}]`); await nap(30); await answered(); for (const x of doc.querySelectorAll('details')) x.open = true; if (k === 'unknown') press(buttonWith(W[l].ask.g)); const s = buttonWith(W[l].share.b); if (s) s.click(); lookAt(k); press(buttonWith(W[l].again)) }
    }
    same([...new Set(wrong)].slice(0, 12).join('; '), '');
  },
  async 'what to do stands on the first screen of a phone'() {
    F.style.height = '640px'; const wrong = [];
    try { for (const l of ['en', 'ar']) { await open('lang=' + l, { width: 360 }); if ($('#pick').getBoundingClientRect().bottom > 640) wrong.push(l + ' the button to choose'); for (const k of Object.keys(W[l].ex)) { press(`[data-k=${k}]`); await nap(30); await answered(); await nap(30); const e = $('.go') || $('#verdict'), b = e.getBoundingClientRect(); if (b.top < 0 || b.bottom > 640) wrong.push(`${l} ${k}: ${Math.round(b.top)} to ${Math.round(b.bottom)}`); press(buttonWith(W[l].again)) } } } finally { F.style.height = '' }
    same(wrong.join('; '), '');
  },
  async 'every control has a name, and the keyboard reaches the answer'() {
    await open(); await check(file(SAMPLES[16].name, SAMPLES[16].bytes)); same(doc.activeElement, $('#verdict'), 'focus'); press(buttonWith(W.en.ask.g));
    const bad = [...doc.querySelectorAll('button,a,input:not([type=file]),summary')].filter(e => e.offsetParent && !(e.textContent.trim() || (e.labels && e.labels.length))); same(bad.length, 0, 'without a name'); same(doc.querySelectorAll('h1').length, 1, 'h1');
    const ids = [...doc.querySelectorAll('[id]')].map(e => e.id); same(ids.length, new Set(ids).size, 'ids twice');
  },
  async 'a browser without WebAssembly gets no answer, and is told why'() {
    await control('modules=off'); try { await open(); same(await check(file(SAMPLES[0].name, SAMPLES[0].bytes)), 'nocore'); same(txt('#verdict'), W.en.nocore.h) } finally { await control('modules=on') }
  },
  async 'page and core draw the same pattern'() {
    await open(); const core = await openCore(await (await fetch('/plain.wasm')).arrayBuffer());
    for (const s of SAMPLES) { const m = core.ask({ do: 'cells', hash: s.hash }).motifs, grid = Array.from({ length: 16 }, () => Array(32).fill('.')); for (const [x, y, w, k] of patternCells(s.hash, 2)) for (let i = 0; i < w; i++) grid[y][x + i] = k ? 'i' : 'o'; same(grid.map(r => r.join('')).join('|'), m[0].map((r, i) => r + m[1][i]).join('|'), s.file) }
  },
  async 'a file of 60 MB, stopped and then read to the end'() {
    await open(); const part = new Uint8Array(1 << 20).fill(97), big = new win.File(Array(60).fill(part), 'big-1.2.exe'); choose([big]); await until(() => $('#loom').classList.contains('busy'), 'reading'); press('#stop'); await until(() => !$('#loom').classList.contains('busy') && $('#answer').hidden, 'stopping');
    choose([big]); await until(() => !$('#answer').hidden, 'the answer', 30000); same(txt('#answer code').replace(/ /g, ''), BIG);
  }
};
const BIG = '/*BIG*/';   // worked out by the server with another program

/** Texts with less than 4.5 (large ones: 3) to what is behind them. */
const pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
function rgba(c) { pen.clearRect(0, 0, 1, 1); pen.fillStyle = '#000'; pen.fillStyle = c; pen.fillRect(0, 0, 1, 1); const d = pen.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255] }
const light = c => { const f = c.slice(0, 3).map(v => { v /= 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4 }); return .2126 * f[0] + .7152 * f[1] + .0722 * f[2] };
function contrast() {
  const out = [], walk = doc.createTreeWalker(doc.body, 4);
  for (let n; (n = walk.nextNode());) {
    const e = n.parentElement; if (!n.data.trim() || !e.offsetParent || e.closest('script,noscript,.skip,button:disabled')) continue;
    const s = win.getComputedStyle(e), layers = []; for (let p = e; p; p = p.parentElement) { const b = rgba(win.getComputedStyle(p).backgroundColor); if (b[3] > 0) { layers.push(b); if (b[3] > .99) break } }
    let back = [255, 255, 255]; for (const l of layers.reverse()) back = back.map((v, i) => v * (1 - l[3]) + l[i] * l[3]);
    const a = light(rgba(s.color)), b = light(back), r = (Math.max(a, b) + .05) / (Math.min(a, b) + .05), px = parseFloat(s.fontSize), large = px >= 24 || (px >= 18.66 && +s.fontWeight >= 600);
    if (r < (large ? 3 : 4.5)) out.push(`${r.toFixed(2)} "${n.data.trim().slice(0, 30)}"`);
  }
  return out;
}

(async () => {
  const s = await (await fetch('/test/data.json')).json(); W = s.words; for (const [k, v] of Object.entries(W.en.chip)) KEYS[v] = k;
  SAMPLES = s.samples.map(x => ({ ...x, bytes: Uint8Array.from(atob(x.data), c => c.charCodeAt(0)) }));
  PARTS = s.parts.map(x => ({ ...x, bytes: Uint8Array.from(atob(x.data), c => c.charCodeAt(0)) }));
  for (const [name, f] of Object.entries(tests)) {
    if (only && !name.includes(only)) continue;
    const t0 = performance.now(); let error = '';
    try { await f() } catch (e) { error = String(e && e.message || e) }
    results.push({ name, error, ms: Math.round(performance.now() - t0) }); LOG.textContent += `${error ? 'BAD ' : 'ok  '} ${name}${error ? ': ' + error : ''}\n`;
    await fetch('/control?step=' + encodeURIComponent(name));
  }
  await fetch('/result', { method: 'POST', body: JSON.stringify({ agent: navigator.userAgent, results }) }); document.title = 'done';
})();
