// The list lies on the host in small pieces. The core says which pieces it needs and what they mean; this file only fetches them.
// Rule: what does not load is handed over as null, and the core then says "listfail". It never becomes "not on our lists".

const isDay = d => /^\d{4}-\d\d-\d\d$/.test(d) && !isNaN(Date.parse(d));

/** Lists that change every day. When one of them does not answer, its part of our list stands still, and the page says so after a week. */
const PARTS_OF_LIST = ['winget', 'cask', 'scoop'];

/** load(path, fresh) gives the text of one file of the list or throws. */
function makeList(load) {
  const kept = new Map(), KEEP = 10 * 60e3;   // after ten minutes a page that stays open asks again
  let now = null;
  async function text(path, fresh) {
    const old = kept.get(path);
    if (old && !fresh && Date.now() - old.at < KEEP) return old.text;
    try { const s = await load(path, fresh); kept.set(path, { at: Date.now(), text: s }); return s } catch { return null }
  }
  return {
    get now() { return now },
    /** What the list says about itself: { day, files }. Null if it cannot be reached. */
    async about() {
      try { const j = JSON.parse(await text('now.json', false)); if (j.form === 1 && isDay(j.day)) now = { day: j.day, files: Number(j.fingerprints) || 0, behind: PARTS_OF_LIST.map(k => [k, (j.sources || {})[k]]).filter(([, d]) => isDay(d) && Date.parse(j.day) - Date.parse(d) > 7 * 864e5) } } catch { /* an older answer stays */ }
      return now;
    },
    /** f: { name, size, hash, head }, or { hash, typed: true } if there is no file. Gives the answer of the core with the file in it. */
    async decide(f) {
      const core = await CORE, got = {}, typed = !f.name;
      if (!core) return { key: 'nocore', file: f };
      const question = { do: 'decide', name: f.name || '', size: f.size || 0, hash: f.hash, head: f.head || '', today: today(), typed, got, last: false };   // when the core asks, `part` joins it: the fingerprint without the signature part
      for (let i = 0; i < 9; i++) {
        const a = askCore(core, question);
        if (a.want) await Promise.all(a.want.map(async p => { got[p] = await text(p, false) }));
        else if (a.again) { await Promise.all(a.again.map(async p => { got[p] = await text(p, true) })); question.last = true }
        else if (a.count) question.part = f.part = f.blob ? (await finger.of(new Blob(a.count.map(([from, to]) => f.blob.slice(from, to))))).hash || null : null;
        else if (a.key) return { ...a, file: f };
        else break;
      }
      return { key: 'listfail', tone: 'grey', rank: 5, file: f };
    },
    forget() { kept.clear() }
  };
}

/** Loads from an address. Always asks the host whether its piece is still the newest: a report has to arrive on the same day. */
const fromAddress = base => async (path, fresh) => {
  const stop = new AbortController(), clock = setTimeout(() => stop.abort(), 15e3);
  try {
    const r = await fetch(base + path, { cache: fresh ? 'reload' : 'no-cache', credentials: 'omit', referrerPolicy: 'no-referrer', signal: stop.signal });
    if (!r.ok) throw new Error('HTTP ' + r.status);
    return await r.text();
  } finally { clearTimeout(clock) }
};
/** Loads from a small list inside the page. A piece that is not in there is empty. */
const fromInside = box => {
  const { edition } = JSON.parse(box.files['now.json']);
  return async path => {
    if (path in box.files) return box.files[path];
    if (!/^[pn]\//.test(path)) throw new Error(path);
    return `#knownfile 1 ${path.replace(/^p\/|\.txt$/g, '')} ${box.day} 0${edition ? ' ' + edition : ''}\n`;
  };
};
/** A list that cannot be reached. */
const noList = makeList(() => Promise.reject(new Error('no list')));
