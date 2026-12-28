# core

Which file is it? This is the one place where the page, the command and the builder of the list agree: the fingerprint (SHA-256), the form of the list, the order of the decisions, the comparing of names, the pattern, the answer of GitHub.

It reads no disk and asks no network. No crates of other people. MIT licence.

## One door
`ask(text) -> text`, JSON in and JSON out, the same in Rust and in the module for the page. When it needs a piece of the list, it says which one; fetch it, put it into `got` and ask again.

```js
const got = {}; let last = false, part, a;
for (;;) {
  a = c.ask({ do: 'decide', name, size, hash, head, today: '2026-12-28', got, last, part });
  if (a.want) for (const p of a.want) got[p] = await load(p);              // the text, or null when it did not load
  else if (a.again) { for (const p of a.again) got[p] = await loadPastTheCache(p); last = true }
  else if (a.count) part = await fingerprintOf(a.count);                    // [[from, to], ...] of the file, one after the other; null when it cannot be read
  else break;
}
```

| `do` | Fields | Answer |
|---|---|---|
| `before` | `name`, `size`, `folder` | `key`: `unfinished`, `empty`, `appfolder` or `null` (read the file) |
| `decide` | `name`, `size`, `hash` (64 signs), `head` (first 4,096 bytes as hex, 16 are the least), `today`, `got`, `last`, `typed`, `part` | `want`, `again`, `count` or an answer |
| `worth` | `name`, `head` | `worth`: is this file looked at in a folder? |
| `fingerprint` | `text` | `hash`, or `null` and `n`, the number of signs typed |
| `compare` | `a`, `b` | `key`: `same` or `diff` |
| `cells` | `hash` | `motifs`: two motifs of 16 rows with 16 signs: `.` empty, `o` outer, `i` inner colour |
| `tidy` | `name` | `tidy`, `seen`, `key` |
| `repo` | `text` | `repo`, `project`, `releases`, or `error: 'notgh'` |
| `github` | `repo`, `name`, `hash`, `today`, `project`, `releases` | `project` or `noproject` with `g` and `more`, or `error`: `none`, `norel`, `limit`, `net` |

Every answer has `key`, `tone`, `rank` (order in a folder) and `exit` (exit code of the command). A question that cannot be understood gives `{"error":"ask"}`.

## Rules that the tests hold fast
- A piece that is missing, cut off, too old, of another place or with one bad line counts as not loaded: `listfail`, never `unknown`. Only `disguised` is said without a list.
- `disguised` comes before every other answer except `withdrawn`, also when the list knows the file. Then `entry` says what is inside.
- `doubts` in an answer are reasons not to be sure: `said`, `maker`, `aged` (list older than 14 days), `behind` (a piece of another day or edition than `now.json`). With one of them `known` and `old` are gold with exit code 4.
- `sign` says whether it is worth looking at the signature in Windows, `why` which kind of `disguised` or `script` it is, `phone` that it is an app for phones.
- A piece that does not fit to `now.json` is asked for once more, together with `now.json`.
- `withdrawn` needs a public report with an https address, or the line is refused.
- "New" means less than seven days **of the list**. The visitor's clock cannot make a new file look old.
- One fingerprint may have several lines: withdrawn, replaced, known, new, old, in this order. `replaced` does not count while the same list still has the file.
- `part`: a small signed Windows program whose own fingerprint is on no list, but without its signature part it is the same as a loader that we fetched. Never `known`: the signature part can carry data that the program reads. Lines of the list `own-part` count only here, and no other line does.
- On GitHub all 64 signs are compared, in the list the first 32. A project is blue only from 1,000 stars and one year on, and not when its version is a few days old and hardly fetched, or when GitHub leads to another name.
- A signer's name that is only read from the file is never shown on the page. The module cannot even read it.

## Build and test
```
sh build.sh                                   dist/simd.wasm and dist/plain.wasm
cargo test --offline --release                values, damaged pieces, wrong answers, odd names, made-up Windows programs
cargo build --offline --release --example ask
node tests/module.js                          module against Rust: 40,000 questions, every file size up to 300 bytes
node tests/browser.js PAGE.html               a page that checks the module in the browser that opens it
node tests/large.js 5                         more than 4 GB; compare with: cargo run --release --example large 5
node tests/speed.js 1024
```
