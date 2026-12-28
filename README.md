<p align="center"><img src="docs/pictures/icon.svg" width="88" height="88" alt=""></p>

<h1 align="center">KnownFile / ملف معروف</h1>

<p align="center"><b>You downloaded a program. Is it the file you wanted?</b></p>

<p align="center">English · <a href="README.ar.md">العربية</a></p>

Drop the file on **[the page](https://mabdelbaky1-lab.github.io/knownfile/)**. It compares the file with public lists of known program files and tells you which one it is: the same as a recorded file down to the last bit, or not. **The file stays on your device.** Nothing to install, no account, free.

<p align="center"><img src="docs/pictures/known-en.png" width="820" alt="The page with an answer: Known file. This is the same file as Hello Tool 2.4.1. Two woven patterns, one for the own file and one for the file in the list, are the same."></p>
<p align="center"><sub>Every file has its own woven pattern. Same pattern, same file. The program in this picture is made up.</sub></p>

## What you learn

| Answer | It means |
|---|---|
| **Known file** | It is the file that a public list recorded, under which name and entry, from which address and since when |
| **Known, but look closer** | The same, but something is not sure: an older entry of another maker has this name, the list is more than two weeks old, or the entry was taken off by a change that speaks of a harmful program and nobody here has read about it yet |
| **Known, but new on the list** | The same, but it came in less than seven days ago. If it can wait, wait |
| **Known, no longer on the list** | It was recorded once and then dropped, usually because there is a newer version |
| **Same program, other notes** | A loader that the maker makes anew for each download, such as those of Chrome and Firefox. The program inside is the one that we fetched ourselves, only the maker's notes in it differ |
| **Right name, other file** | The list knows a file with this name, but yours is another one inside |
| **Replaced on the list** | Another file took its place under the same version number |
| **Taken off the list** | It was recorded and then taken off after a public report. The page says when, and shows the report. Do not open it |
| **In disguise** | It looks like a document or a picture, and in truth it holds a program or starts one. Do not open it, even if a list knows the program |
| **Not on our lists** | That is not a warning. Many honest files are on no list. The page then asks where you got the file, and helps you on |

After a miss, the page can also ask GitHub whether a certain project published this file. Only a project with at least 1,000 stars that is older than a year gets the colour of a known file, because anyone can open a project. You can compare two downloads, check a whole folder, and read everything in English or in Arabic.

## What it cannot do

- **It is no promise that a program does no harm.** It tells you which file you have, not how the file behaves.
- A harmful file can come from the maker's own address, and then a list records that one too. In November 2026 an unsigned installer of PDFCreator, which users reported as harmful, stood on winget's list for four days ([the public report](https://github.com/microsoft/winget-pkgs/issues/489061)). The signed one has been back since then. That is why new entries are marked, and why entries that were taken off stay in our list.
- Some installers are made anew for every visitor and can be on no list. Chrome, Firefox, Opera and Dropbox do that. On Windows we compare the program without the maker's notes. If that does not fit either, for example because the maker's program is newer than our list, the page shows you how to look at the signature. For Firefox on the Mac it can only say that this is normal, and where to get the file.
- Anyone can propose an entry for winget, even one with the name of a well-known program. So look at the entry that the page names, for example `7zip.7zip`: does it belong to the maker you wanted?
- Two downloads that are the same prove little if both came from the same place.
- It knows nothing about files that nobody has recorded, and the lists hold no apps for phones.

**How often does it know a file?** On 28 December 2026 we fetched well-known programs the way a person does, by the button on the maker's page. The lists knew **69 of 85** for Windows and **20 of 30** for the Mac. Most of the misses on Windows were small loaders. We fetch some of these loaders ourselves every day now.

## In the terminal

`knownfile` gives the same answers in the same sentences, on Windows, Mac and Linux.

```
knownfile setup.exe                              one file
knownfile Downloads                              every program in a folder
knownfile --project owner/project tool.zip       if no list knows it: ask GitHub for this project
knownfile --compare first.exe second.exe         are two downloads the same file?
knownfile --lang ar setup.exe                    in Arabic
knownfile --json setup.exe                       for other programs to read
```

With `knownfile menu add`, Windows shows **Which file is this?** when you click a file with the right mouse button. It is one entry for your own user, it needs no administrator, and `knownfile menu remove` takes it away again.

| Exit code | Meaning |
|---|---|
| 0 | known, also when it is no longer on the list |
| 2 | something failed: file not read, list not loaded |
| 3 | no list knows it. Also with `--compare`, when two downloads are the same and the list says nothing about them |
| 4 | look closer: new, replaced, same program with other notes, right name and other file, an entry that is not sure, or a project on GitHub that few people know |
| 5 | do not open |

With several files the most urgent one counts, in the order 5, 2, 4, 3, 0.

To build it you need [Rust](https://rustup.rs) and nothing else, because the program uses no code of others:

```
cargo install --git https://github.com/Mabdelbaky1-lab/knownfile knownfile
```

It fetches the list with `curl`, which Windows 10 and 11, the Mac and most Linux systems bring along.

## Who learns what

- **Nobody gets your file.** Your own computer works out its fingerprint: 64 signs that stand for everything inside.
- **The host of the page and the list** sees your internet address and which of 4,096 pieces of the list you ask for. Hundreds of files share each piece. For some answers it also sees one of 4,096 pieces with file names, and then perhaps one or two more pieces of the list. It never sees the name itself. But when the list knows the name of your file and not the file, the host could mostly work out from these pieces which program that name belongs to: for 96 of 100 names no other name leads to the same pieces.
- **GitHub** learns the name of a project and your internet address, and only if you ask for it.
- No statistics, no cookies, no other host. A rule in the page forbids your browser to send anything anywhere else.

## How the list is made

Every day a program on GitHub's computers makes the list anew. All of it can be read [in this project](list).

1. It copies three public lists with their history: **winget** and **Scoop** for Windows, **Homebrew** for the Mac. Volunteers and Microsoft keep them, and each entry has the fingerprint of a file and the address it was taken from.
2. It fetches a few well-known loaders from the makers' own addresses, works out their fingerprints and deletes them. Nothing is ever started.
3. For each fingerprint it notes since when it is known, and whether it is of today, older, replaced or taken off. "Taken off after a report" is only said when a person has read a public report. These entries stand in one file that is kept by hand, with a link to each report. As long as nobody has read what a change says about a harmful program, the page says just that.
4. If something looks wrong, for example a list that has suddenly shrunk, the old list stays, and the page says how old it is.
5. One line for each day goes into a public log, with the fingerprint of the whole list. So anybody can see that nothing was changed later in silence.

The page compares the first 32 of the 64 signs. To build another file that fits an entry of the list is out of reach for the computers of today; [SECURITY.md](SECURITY.md#what-nobody-can-take-away) names the one exception.

## Is an entry wrong?

Please tell us: **[report a wrong entry](https://github.com/Mabdelbaky1-lab/knownfile/issues/new?template=wrong-entry.yml)**. The page shows your file as another program, a maker's file is marked although nothing is wrong with it, or a report is missing. The fingerprint and one sentence are enough. **Never attach the file itself.** A correction goes into the list as soon as a person has looked at it, without waiting for the next day.

Something that others could misuse? [SECURITY.md](SECURITY.md) says how to write so that only we can read it.

## Where the data come from

| Source | What we take | Licence |
|---|---|---|
| [winget-pkgs](https://github.com/microsoft/winget-pkgs) | name, version, address, fingerprint, day | MIT, Copyright (c) Microsoft Corporation |
| [Homebrew Cask](https://github.com/Homebrew/homebrew-cask) | the same | BSD-2-Clause, Copyright (c) 2013-present, Homebrew contributors |
| [Scoop](https://github.com/ScoopInstaller): Main, Extras, Versions, Java, Nonportable, and [Games](https://github.com/Calinou/scoop-games) | the same | Unlicense; Games: CC0 |
| Makers' own addresses | the fingerprint of a few loaders | facts that we worked out ourselves |
| GitHub, only when you ask | the fingerprints that GitHub gives for the files of a project | facts from GitHub's public interface |

We take facts only: no descriptions, no logos. The full licence texts stand in [CREDITS.md](CREDITS.md). KnownFile is not connected with any of the makers named here or in the list.

## Other ways

| | Good for | But |
|---|---|---|
| The signature in Windows (**Properties**, **Digital Signatures**) | seeing who signed a file. Look there too: it fills many gaps of a list | some honest programs, such as 7-Zip, are not signed, and you have to know which name is the right one |
| `winget install`, Homebrew, Scoop | installing without looking for a page at all. They check the fingerprint by themselves | they cannot tell you what a file is that you already have |
| [VirusTotal](https://www.virustotal.com) | what many antivirus programs say about a file | it does not say which of the files with this name is the maker's |

## Build and test

`./check.sh` runs everything in about a minute: the core, the list, the command, the words in both languages, the page. You need Rust, Node 22 or newer and Python 3.

`core` holds the decisions, once for page and command. `list` makes the list, `page` is the page, `cli` is the command, and [`words.js`](words.js) holds every sentence in both languages. Changes: [CHANGELOG.md](CHANGELOG.md).

MIT licence. AI tools helped in the process.
