# The list

`knownfile-list` reads the public lists of program files with their histories and writes small pieces that the page and the command look into. No other crates, only `git`, `curl` and `gzip`. The form of the pieces stands in `samples/README.md`.

| Command | What it does |
|---|---|
| `copy.sh FOLDER` | copies winget, Homebrew and six Scoop buckets with their histories |
| `knownfile-list build` | sets the states and writes the pieces |
| `knownfile-list check` | the brakes: exit code 0 may go out, 3 stopped |
| `knownfile-list patch` | puts `reports.tsv` into the last good list, without reading the big lists |
| `knownfile-list own` | fetches the loaders of `loaders.tsv`; works only with `KNOWNFILE_FETCH=yes`, and that is set only on GitHub's computers |
| `record.sh` | one line in `log.tsv`, and one issue while the list is not up to date |

Measured on 28 December 2026 on GitHub's Linux computer: copying 1.7 minutes, building 1.8 minutes (4.7 GB of memory), the whole job with the second try and the brakes 6.5 minutes; `patch` with everything around it 2 minutes. The list then had 1,280,787 fingerprints (374,094 winget, 7,823 Homebrew and 5,600 Scoop of that day, the rest older ones) and 694,676 file names.

Tests: `cargo test --offline`, then `cargo build --release --offline`, `python3 -I test/whole.py` (the whole builder, every brake with a spoiled list) and `python3 -I test/record.py`. `python3 -I test/faults.py` puts faults into a copy of the builder and expects that the tests see them (about 4 minutes).

## What the states mean
- empty: the file is in the list today. The day is the first day of its present time there. A change can carry any date, so a day never goes back below that of the change before it.
- `old`: not in the list any more, and nothing else is known. No warning.
- `replaced`: another fingerprint took its place under the same name, version, kind of computer and ending. Not for test versions that change every day (nightly and so on, or four files under one version).
- `old` or `replaced` with the mark `said`: the change that took it off speaks of a harmful program or a break-in. The page says so in gold, and that nobody has read about it yet, until a person writes a line in `data/reports.tsv` (it was bad) or in `data/read.tsv` (there was nothing).
- Mark `maker`: in winget an older entry of another publisher has the same program name. In 13,067 entries of 28 December 2026 this hit 31, most of them honest.
- `withdrawn`: only from `data/reports.tsv`, written by a person who has read the report.
- If Homebrew replaced a file in the last 30 days and Scoop still has it under the same version (or the other way round), the careful one counts.
- `own-part`: our own loaders without the signature part. Makers write data for each visitor into that part.

## What stands in `data/`
| File | Who writes it |
|---|---|
| `reports.tsv` | a person. A change starts the job at once; the entry is out a few minutes later, also on a day when a big list is broken |
| `read.tsv` | a person: fingerprint, day and address, when a removal sounded bad and was not |
| `loaders.tsv` | a person: address and the signer that Windows must show (for a private person only the first 16 signs of the SHA-256 of the name) |
| `fixed.tsv` | a person: 20 old fingerprints that must always be there |
| `own.tsv`, `visitor.tsv`, `log.tsv` | the daily job |

## How the list could be poisoned, and what stands against it
| Attack or accident | What happens |
|---|---|
| A harmful file gets onto winget, as one under the name of PDFCreator did in November 2026 | New files are called new for seven days. If it is replaced, the old fingerprint turns to `replaced` by itself. If it is only taken off, it turns to `old`. If the change speaks of a harmful program, the page says at once that nobody has read about it yet; if not, **nobody is warned until a person writes a line in `reports.tsv`**. The job lists what is worth reading in the summary of each run, also the older ones |
| An entry of somebody else with the name of a well-known program | The page names the entry, such as `somebody.WellKnownApp`, and asks whether it belongs to the maker. If another publisher had the name first, it is gold |
| A change with a date of long ago, so that a bad file does not look new | The day of the change before counts |
| A bad file under an old version number | It counts from its own day, not from the day of the version |
| `https://good.com@bad.com/`, hidden signs, signs that turn the text, HTML, endless names | The real host is shown; hidden signs go; texts are cut; everything is shown as text only |
| Somebody names his file `7z2606-x64.exe` in his own entry | A file name leads to the program that had it first. Names used by more than three makers, and names such as `1.1.zip` that say nothing, lead nowhere |
| Thousands of entries at once, or many files exchanged under the same version | Brake: more than 10,000 new or 1,000 exchanged in a day |
| Somebody puts a false "last good list" among the artifacts | Only those of our own runs on `main` are looked at. Each is counted again and must be the one that `log.tsv` names; a wrong one does not end the search |
| A store on the way still holds a piece from before a report | Each piece names its edition. The page asks again, and says so if that does not help |
| The maker's server gives out a bad loader | Windows must find the signature valid and with the known name, twice, else the line stays out |
| **Not covered** | A bad file with the maker's real signature. A bad file that nobody notices. Our repository or GitHub itself broken into |

## The brakes
Hard, open only when the fault is gone: a line with a wrong form, more than 100 strange entries left out (a single one is left out and the list goes on), a piece that page and command could not read, other bytes in the second try, an old fingerprint missing or more than 4 of 20 with other words, a report that did not arrive, a piece over 40 KB packed, less than 300,000 / 6,000 / 4,000 entries of winget / Homebrew / Scoop, a day before that of the last list.
Soft, open by themselves when the same state has lasted three days: less than 98 % of the last list (all together, each list, file names), the flood, the many exchanged files.
When a brake holds, nothing is published. The page goes on with the last good list and says how old it is; `log.tsv` has a line with the reason, an issue is opened, the run is red.
When one list does not answer or has a new form, its part of the last good list stays and the others go on. `now.json` has the day of each list.

## A year without a person: what will break first
1. **GitHub's own building blocks** (most likely). The actions are pinned to one change each. GitHub switches off old versions of Node from time to time, then these steps fail on one day for ever. The page keeps its last list and says so. Repair: new numbers in `list.yml`.
2. **Addresses of the loaders.** One of twelve changes its address or its signer. Its line stays as it was, newer loaders of this maker are unknown; after 30 days an issue says so. Repair: `loaders.tsv`.
3. **Signers and names for visitors** in `visitor.tsv` get old in the same way. The page shows the day on which we looked. The line for Firefox on the Mac is looked at by nobody: if Mozilla stops changing that file for each visitor, the line should go. Measured on 28 December 2026: the button gives another file each time, for the Mac and also for the full Windows installer.
4. **winget, Homebrew or a bucket moves or changes its form.** Its part stays at its old day, the rest goes on, an issue says so. The last good list is kept for 60 days as an artifact and made new with each good day, so this can go on for long. Only if nothing goes out for 60 days is it gone, and then a broken list means no list at all until somebody looks.
5. **The schedule.** GitHub stops schedules in repositories without any change for 60 days. The line in `log.tsv` is a change each day, so this should not happen; it can if writing is refused for 60 days.
6. **Size.** On 28 December 2026 a piece had 19 KB packed (the biggest 23 KB) and all files together 239 MB. With about 1,300 new fingerprints a day a piece grows by about 7 KB in a year. The brake is at 40 KB, GitHub Pages ends at 1 GB. GitHub also stops a publishing that takes longer than 10 minutes; whether 8,194 files with 246 MB stay below that is not tried yet.
7. **Reports.** Nobody reads them, so bad files found after today are at best called replaced, old or "nobody has read about it yet", never withdrawn. After two weeks without a new list the page no longer says "known" in blue. This is the one thing that really needs a person: five minutes a week with the summary of the last run.
