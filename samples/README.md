# Samples: the form of the list, and 30 files to test with

- `real/p/`: five real pieces of the list. 7-Zip 26.06 is in `9b6`, PDFCreator Free 6.3.1 in `533` (taken off) and `842` (the file that took its place), HubDev in `107`.
- `list/v1/`: a small made-up list. It knows some of the made-up files. One piece is missing, one is cut off, one belongs to another place: on purpose.
- `files/`: 30 made-up files, none is a program. `expected.tsv` says under which name each one is to be tested (two names are not allowed on Windows, so the files have numbers) and which answer it must give **on 28 December 2026**.
- `names.tsv`: how names are tidied, and the first 16 signs of their SHA-256.
- `make.py` writes everything except `real/` again, always the same bytes.

## Form of a piece, `p/9b6.txt`
First line `#knownfile 1 9b6 2026-12-28 1`: form 1, which piece, day of the list, number of lines that follow. Every line ends with a line feed, also the last one. If the piece is another one, or the number of lines is wrong, or the last line feed is missing, then the piece counts as **not loaded**.

Then 13 fields with tabs between them: rest of the fingerprint (29 signs), state, day, day of the state, list, name in the list, version, kind of computer, host, program, maker, file name, report. A field can be empty. A reader ignores further fields at the end, so that the form can grow.

**One fingerprint, two programs:** two lines one after the other with the same field 1 (at most four). The first is the best one. The state is the same in both if it is `withdrawn`.

## Form of a name piece, `n/4af.txt`
First line `#knownfile 1 n/4af 2026-12-28 118`. Then two fields: first 16 signs of the SHA-256 of the tidied name, and the first 32 signs of the fingerprint of the newest entry with this name.
`now.json` says in `name_signs` how many signs the pieces are divided by. It is 3 and not 2 as first planned: with 2 a piece would be over 50 KB packed.

## `now.json`
`day`: day of the list. `earliest`: pieces older than this day are to be fetched again, not used (two days before `day`, because a browser or a server on the way may still hold a piece of yesterday). `whole`: SHA-256 over all pieces in the order `p/`, `n/`, `visitor.tsv`, names sorted. `sources`: newest day that each list was changed.

## `visitor.tsv`
First line as in a piece. Then: tidied file name, program, signer that Windows showed, day on which we looked, the maker's address.
