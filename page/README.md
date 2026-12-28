# The page

Plain HTML, CSS and JavaScript, no packages. Build it with `sh core/build.sh` and `node page/build.mjs`:

- `dist/web`: the files for the web. The daily list lies beside them as `list/v1/`.
- `dist/knownfile.html`: everything in one file for the disk. It asks the public address for the list.
- `dist/try.html`, only with `--try FOLDER`: the same with a small list inside, for trying it out before the list is public. `node page/try/make.mjs FOLDER` writes such a list: 147 real entries of 28 December 2026.

| File | What it does |
|---|---|
| `../words.js`, `words-page.js` | every sentence in both languages; the second holds those that only the page needs |
| `finger.js` | reads a file piece by piece in a worker and works out its fingerprint |
| `door.js` | loads the core, which makes every decision |
| `list.js`, `github.js` | fetch what the core asks for |
| `weave.js`, `share.js` | the pattern; the link and the picture of an answer |
| `app.js` | everything that a person sees |

## Two rules
- What comes out of a list, a link or a file name goes into the page as text, never as HTML.
- A piece of the list that did not load is no answer. It never becomes "not on our lists".

## A shared link
`#file=<fingerprint>` carries only the fingerprint, and `&project=owner/project` after an answer from GitHub. Whoever opens it asks the list anew, so a made-up link cannot praise a file. Answers that praise nothing travel as a word: `#kind=nameclue`, `visitor`, `disguised`, `script`. The name of the file is never in it.

## Tests
`node page/test/run.mjs chrome` (or `firefox`, `edge`, and `safari` for Safari's engine on a Mac) runs the page in a real browser with the files of `samples/`. `--only TEXT` runs a part. `node page/test/faults.mjs` puts mistakes into the page and wants the tests to notice each one. `tests/words.mjs` looks at the texts of both word files.
