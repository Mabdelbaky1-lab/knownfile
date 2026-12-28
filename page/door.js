// The way into the core (../core, Rust): the same decisions for the page and for the command. Its questions stand in core/README.md.
// The function needs nothing from outside, because its text also runs in the worker.

/** Opens the module. The first form is faster but needs a newer browser; the second runs nearly everywhere. */
async function openCore(forms) {
  const bytesOf = async s => s.startsWith('b64:') ? Uint8Array.from(atob(s.slice(4)), c => c.charCodeAt(0)) : (await fetch(s)).arrayBuffer();
  let module = null, x = null;
  for (const f of forms) try { module = await WebAssembly.compile(await bytesOf(f)); x = new WebAssembly.Instance(module, {}).exports; break } catch { x = null }
  if (!x) return null;
  const SIZE = 1 << 20, at = x.buf();
  const bytes = (p, n) => new Uint8Array(x.memory.buffer, p, n);   // the memory can grow: never keep this
  const hex = p => Array.from(bytes(p, 32), b => b.toString(16).padStart(2, '0')).join('');
  return {
    start: () => x.start(),
    add(chunk) { for (let o = 0; o < chunk.length; o += SIZE) { const s = chunk.subarray(o, o + SIZE); bytes(at, SIZE).set(s); x.add(s.length) } },
    peek: () => hex(x.peek()),
    end: () => hex(x.end()),
    /** One question as an object, the answer as an object. If the core stops, it is opened anew and there is no answer. */
    ask(question) {
      try {
        const q = new TextEncoder().encode(JSON.stringify(question));
        bytes(x.room(q.length), q.length).set(q);
        const p = x.ask();
        return JSON.parse(new TextDecoder().decode(bytes(p, x.len())));
      } catch { x = new WebAssembly.Instance(module, {}).exports; return { error: 'stopped' } }
    }
  };
}
