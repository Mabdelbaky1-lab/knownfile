// Opens the module and speaks with it. Works in a page, in a worker and in Node.
//   const c = await openCore(bytes)          bytes: dist/simd.wasm or dist/plain.wasm, see hasSimd()
//   c.start(); c.add(chunk) ...; c.peek(); c.end()          the fingerprint as 64 signs
//   c.ask({ do: 'decide', ... })             the answer as an object
// If the module ever stops with an error, `ask` and `end` throw. That is no answer, never a "not found": open the module anew.
const hasSimd = () => WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]));
async function openCore(bytes) {
  const x = (await WebAssembly.instantiate(bytes, {})).instance.exports, PIECE = 1 << 20;
  const view = (at, n) => new Uint8Array(x.memory.buffer, at, n); // made anew each time: the memory can grow
  const hex = at => { let s = ''; for (const b of view(at, 32)) s += b.toString(16).padStart(2, '0'); return s };
  const to = new TextEncoder(), from = new TextDecoder();
  return {
    start: () => x.start(),
    add(chunk) { for (let o = 0; o < chunk.length; o += PIECE) { const s = chunk.subarray(o, o + PIECE); view(x.buf(), PIECE).set(s); x.add(s.length) } },
    peek: () => hex(x.peek()),
    end: () => hex(x.end()),
    raw(text) { const q = to.encode(text), at = x.room(q.length); view(at, q.length).set(q); const a = x.ask(); return from.decode(view(a, x.len())) },
    ask(question) { return JSON.parse(this.raw(JSON.stringify(question))) },
    memory: () => x.memory.buffer.byteLength,
  };
}
if (typeof module !== 'undefined') module.exports = { openCore, hasSimd };
