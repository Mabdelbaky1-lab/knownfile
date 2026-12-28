// The question to GitHub. The page asks directly and only after a press on the button: once for the project, once for its newest versions.
// Reading the address and comparing the fingerprints is the work of the core.

async function askApi(address) {
  const stop = new AbortController(), clock = setTimeout(() => stop.abort(), 15e3);
  try {
    const r = await fetch(address, { headers: { accept: 'application/vnd.github+json' }, referrerPolicy: 'no-referrer', credentials: 'omit', signal: stop.signal });
    return { status: r.status, body: await r.text(), remaining: r.headers.get('x-ratelimit-remaining') || '', reset: r.headers.get('x-ratelimit-reset') || '' };
  } catch { return { status: 0 } } finally { clearTimeout(clock) }
}
/** Gives the answer of the core: { key: 'project' or 'noproject', g, more } or { error, reset }. `asked` keeps what has been read, for older versions. */
async function askProject(typed, f) {
  const core = await CORE, at = askCore(core, { do: 'repo', text: typed });
  if (!at.repo) return { error: 'notgh' };
  const [project, first] = await Promise.all([askApi(at.project), askApi(at.releases)]);
  return withFile(core, { repo: at.repo, project, releases: [first] }, f);
}
async function askOlder(a, f) {
  if (!/^https:\/\/api\.github\.com\/repos\//.test(a.more)) return { error: 'net' };
  return withFile(await CORE, { ...a.asked, releases: [...a.asked.releases, await askApi(a.more)] }, f);
}
const withFile = (core, asked, f) => ({ ...askCore(core, { do: 'github', ...asked, name: f.name || '', hash: f.hash, today: today() }), file: f, asked });
