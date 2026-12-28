// The fingerprint (SHA-256) of a file. `fingerCore` runs in a worker, so that the page stays free, and reads the file piece by piece:
// a file of several gigabytes needs little memory. Without a worker the same function runs on the page itself.

function fingerCore(post, loadCore) {
  const stopped = new Set();
  let ready, line = Promise.resolve();

  async function read(core, id, file) {
    core.start();
    const reader = file.stream().getReader();
    let done = 0, last = performance.now();
    for (;;) {
      const { done: end, value } = await reader.read();
      if (end) break;
      if (stopped.has(id)) { reader.cancel(); return null }
      core.add(value); done += value.length;
      const now = performance.now();
      if (now - last > 120) { last = now; post({ id, at: done / file.size, peek: core.peek() }); await new Promise(r => setTimeout(r)) }
    }
    if (done !== file.size) throw new Error('the size changed');
    return core.end();
  }
  async function one({ id, file }) {
    try {
      const core = await ready, t0 = performance.now();
      if (!core) return post({ id, nocore: true });
      const head = Array.from(new Uint8Array(await file.slice(0, 4096).arrayBuffer()), b => b.toString(16).padStart(2, '0')).join('');
      const hash = await read(core, id, file);
      post(hash ? { id, hash, head, ms: performance.now() - t0 } : { id, stopped: true });
    } catch (err) { post({ id, error: String(err && err.name || err) }) }
  }
  return m => { if (m.forms) ready = loadCore(m.forms); else if (m.stop) stopped.add(m.stop); else line = line.then(() => one(m)) };
}

// FORMS is written by build.mjs: addresses for the web, everything inside for the one file. The worker is made from this text and not from
// a file of its own, because then the rule of the page (Content-Security-Policy) holds for it too: it cannot send anything anywhere.
const finger = (() => {
  const jobs = new Map(), forms = FORMS.map(f => f.startsWith('b64:') ? f : new URL(f, location.href).href);
  let worker = null, send, onPage = null, count = 0;

  function got(m) {
    const j = jobs.get(m.id);
    if (!j) return;
    if (m.at !== undefined) return j.step(m.at, m.peek);
    // Safari's engine does not let the worker of a page on the disk read a chosen file. The page itself may, so it tries once more.
    if (m.error && worker && !j.again) { j.again = true; if (!onPage) (onPage = fingerCore(got, loadCore))({ forms }); return onPage({ id: m.id, file: j.file }) }
    jobs.delete(m.id); j.done(m);
  }
  function withoutWorker() {
    worker = null; send = fingerCore(got, loadCore); send({ forms });
    for (const [id, j] of jobs) send({ id, file: j.file });
  }
  function boot() {
    try {
      const w = worker = new Worker(URL.createObjectURL(new Blob([`${openCore};${loadCore};const f=(${fingerCore})(m=>postMessage(m),loadCore);onmessage=e=>f(e.data)`], { type: 'text/javascript' })));
      w.onmessage = e => got(e.data);
      w.onerror = () => { if (worker === w) withoutWorker() };
      send = m => w.postMessage(m); send({ forms });
    } catch { withoutWorker() }
  }
  boot();
  return {
    /** Gives { hash, head, ms }, { error }, { nocore } or { stopped }. `step(part, state)` is called while a large file is read. */
    of(file, step = () => {}) { const id = ++count; return new Promise(done => { jobs.set(id, { file, step, done }); send({ id, file }) }) },
    stop() {
      for (const id of jobs.keys()) { if (onPage) onPage({ stop: id }); if (!worker) send({ stop: id }) }
      if (worker) { worker.terminate(); boot() }
      for (const [id, j] of [...jobs]) { jobs.delete(id); j.done({ id, stopped: true }) }
    }
  };
})();
/** The core for the questions of the page. Null if this browser cannot run it. */
let CORE = loadCore(FORMS);
/** One question to the core. If it ever stops, there is no answer, and it is opened anew. */
function askCore(core, question) { try { return core.ask(question) } catch { CORE = loadCore(FORMS); return { error: 'stopped' } } }
