// Loads the core (../core, Rust): the same decisions for the page and for the command. core/door.js speaks with it.
// The function needs nothing but openCore, because its text also runs in the worker.

/** forms: addresses, or "b64:" and the module itself. The first is faster but needs a newer browser. Gives null if none runs. */
async function loadCore(forms) {
  for (const f of forms) try {
    return await openCore(f.startsWith('b64:') ? Uint8Array.from(atob(f.slice(4)), c => c.charCodeAt(0)) : await (await fetch(f)).arrayBuffer());
  } catch { /* the next one */ }
  return null;
}
