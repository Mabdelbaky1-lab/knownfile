# Changes

## 1.0.0

The first version. Not published yet.

- **The page:** drop one file, several files or a folder and see which files they are. Nothing is uploaded. English and Arabic, light and dark, phone and desktop.
- **The woven pattern:** every file has its own. Two files have the same pattern only if they are the same.
- **Twenty-one answers**, from "Known file" to "In disguise", each with what to do next and with what it does not tell.
- **Loaders made for each visitor** (Chrome, Firefox, Opera, Dropbox): the program inside is recognised, although every download has another fingerprint.
- **GitHub:** after a miss, ask whether a project published this file.
- **Compare two downloads**, and look up a fingerprint without the file.
- **The list:** winget, Homebrew and Scoop with their histories, and a few loaders that we fetch ourselves. Made anew every day, with a public log. Entries that were taken off after a report stay in it.
- **The command `knownfile`** for Windows, Mac and Linux: the same answers in the same sentences, folders, `--json`, exit codes, and a right-click entry for Windows.

### Planned for 1.1

Nothing here is dropped, it only did not fit into the first version.

- The whole list as one file, for use without internet. `--offline` already reads a copy of the list's folder.
- A state for files that were taken off a list soon after they came in: "we do not know why". Today they count as no longer on the list until a person has read a report.
- All 64 signs compared in a second step, not only the first 32.
- Searching the list by the name of a program.
- A hint when the file is a program for remote control, because callers talk people into installing those.
- Opening the page itself without internet after the first visit.
- Sharing the result of a folder.
- Firefox for the Mac without the maker's notes, as it already works for Windows.
- More loaders: Spotify and Chrome for the Mac, CutePDF. Homebrew's other places for fonts and old programs.
- A faster fingerprint for the command, and for browsers without SIMD.
- F-Droid, if the project agrees.
- `knownfile` in winget and in Homebrew.
- More makers' own lists of fingerprints.

### Later

- A small window for Windows that lets Windows check the signature and shows who signed.
