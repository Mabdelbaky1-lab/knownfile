// Sharing an answer: a link and a picture. Neither holds the name of the file.
// The link never says "known": it carries the fingerprint, and the page of whoever opens it asks the list itself.
// So nobody can build a link that praises a file. Only answers that praise nothing travel as a word.

const PLAIN_KINDS = ['nameclue', 'visitor', 'disguised', 'script'];
const PLAIN_WHYS = ['starter', 'macros'];   // kinds of `script` with words of their own
const BY_FINGERPRINT = ['known', 'fresh', 'old', 'replaced', 'withdrawn', 'unknown', 'project', 'noproject'];
const canShare = a => PLAIN_KINDS.includes(a.key) || (BY_FINGERPRINT.includes(a.key) && /^[0-9a-f]{64}$/.test(a.file.hash));

function shareLink(a, base) {
  if (PLAIN_KINDS.includes(a.key)) return `${base}#kind=${PLAIN_WHYS.includes(a.why) ? a.why : a.key}`;
  return `${base}#file=${a.file.hash}` + (a.g ? '&project=' + a.g.repo : '');
}
/** Reads the part of the address behind the #. Gives null, { bad: true }, { kind } or { hash, repo }. */
function readLink(hash) {
  const q = new URLSearchParams(hash.replace(/^#/, ''));
  if (q.has('kind')) return [...PLAIN_KINDS, ...PLAIN_WHYS].includes(q.get('kind')) ? { kind: q.get('kind') } : { bad: true };
  if (!q.has('file')) return null;
  const h = q.get('file').toLowerCase(), repo = q.get('project') || '';
  return /^[0-9a-f]{64}$/.test(h) ? { hash: h, repo: /^[\w-]{1,40}\/[\w.-]{1,100}$/.test(repo) ? repo : '' } : { bad: true };
}

const INK = { blue: ['#2b3a9b', '#5b9bdc', '#eceef8'], steel: ['#4d5f8c', '#94a9cf', '#eef1f7'], gold: ['#8a5200', '#e2a63a', '#f8f1e6'], red: ['#a02038', '#e5825f', '#f9ebee'], grey: ['#565c7c', '#a4abc6', '#eff0f5'] };

/** Draws the answer, 1200 x 630. o: { tone, hash, chip, head, go, small, on, at, address, made, rtl } */
async function drawPicture(o) {
  const c = document.createElement('canvas'); c.width = 1200; c.height = 630;
  const x = c.getContext('2d'), [dark, light, tint] = INK[o.tone], head = o.rtl ? '"Plex", "Plex Arabic", sans-serif' : '"Kufi", "Plex Arabic", sans-serif', body = '"Plex", "Plex Arabic", sans-serif';
  if (document.fonts && document.fonts.load) await Promise.all([`600 50px ${head}`, `600 30px ${body}`, `400 26px ${body}`, '600 30px "Kufi Arabic"'].map(f => document.fonts.load(f, 'Aa ملف').catch(() => 0)));
  x.fillStyle = '#fff'; x.fillRect(0, 0, 1200, 630);
  x.fillStyle = tint; x.fillRect(0, 0, 1200, 150);
  const at = n => Math.round(n * 9.375);   // whole points, or fine lines would show between the cells
  if (o.hash) for (const [cx, cy, w, inner] of patternCells(o.hash)) { x.fillStyle = inner ? light : dark; const l = at(cx), y = at(cy); x.fillRect(l, y, at(cx + w) - l, at(cy + 1) - y) }
  else { x.fillStyle = light; for (let i = 0; i < 1200; i += 18.75) x.fillRect(i, 0, 1.5, 150) }
  x.fillStyle = dark; x.fillRect(0, 150, 1200, 8);
  x.direction = o.rtl ? 'rtl' : 'ltr'; x.textAlign = o.rtl ? 'right' : 'left'; x.textBaseline = 'alphabetic';
  const side = o.rtl ? 1144 : 56, wide = 1088;
  const lines = (text, font, most) => {
    x.font = font; const out = []; let now = '';
    for (const w of text.split(' ')) { const next = now ? now + ' ' + w : w; if (x.measureText(next).width > wide && now) { out.push(now); now = w } else now = next }
    out.push(now);
    if (out.length > most) { out.length = most; out[most - 1] += ' …' }
    return out;
  };
  const put = (text, font, colour, y, step, most) => { for (const l of lines(text, font, most)) { x.font = font; x.fillStyle = colour; x.fillText(l, side, y, wide); y += step } return y };
  put(o.made ? `${o.chip} · ${o.made}` : o.chip, `600 28px ${body}`, dark, 218, 0, 1);
  if (!o.rtl && 'wordSpacing' in x) x.wordSpacing = '.14em';   // the letters of the headline stand close, as on the page
  const big = lines(o.head, `600 60px ${head}`, 9).length < 3;
  let y = put(o.head, `600 ${big ? 60 : 46}px ${head}`, '#191d3a', big ? 302 : 286, big ? 74 : 57, 3);
  if ('wordSpacing' in x) x.wordSpacing = '0px';
  put(o.go, `600 32px ${body}`, dark, y - 2, 43, 2);
  x.fillStyle = '#cdd2e2'; x.fillRect(56, 516, wide, 1.5);
  put(`${o.small} ${o.on}`, `400 23px ${body}`, '#545a7a', 553, 0, 1);
  put(`${o.at} \u2066${o.address}\u2069`, `600 23px ${body}`, '#2b3a9b', 594, 0, 1);
  return c;
}
