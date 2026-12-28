# Security

People look at KnownFile before they open a file. So a wrong "known" is the worst fault that it can have.

## Please write to us about

- a file that gets the answer **Known file** although no list recorded it
- an entry that was taken off after a report and still shows as known
- a file name, an entry of the list or an answer of GitHub that makes the page run something, or that controls the terminal
- a way to make the page or the command send anything about your file, apart from what the [README](README.md#who-learns-what) says
- a way to change the list, the log or the page without a change that everybody can see in this project

**Please use [Report a vulnerability](https://github.com/Mabdelbaky1-lab/knownfile/security/advisories/new) and not a public issue.** Only we can read what you write there. English or Arabic, both are fine. **Please do not send the file itself**: its fingerprint, its size and the address you got it from are enough.

We try to answer within a week. The notes of the repaired version say what it was, with your name if you like.

An entry is wrong and nobody can misuse that? [This form](https://github.com/Mabdelbaky1-lab/knownfile/issues/new?template=wrong-entry.yml) is the shorter way.

## What is done already

- **No answer is never a good answer.** If a piece of the list is missing, cut off, too old or belongs to another place, the answer is "No answer yet", not "unknown" and not "known".
- **Taken off stays taken off.** Such entries never leave the list, and a match on GitHub cannot replace that answer.
- **A piece from before the last report is noticed.** Every piece of the list names its day and edition. If it does not fit, it is asked for again; if that does not help, nothing is called known without saying so.
- **A disguise is said first.** A real program that is on a list, but is dressed as a paper or a picture, gets "Do not open it".
- **A list that nobody looks after stops praising.** After two weeks "known" is no longer said in blue.
- **32 signs are compared, not fewer.** With 16, somebody could have built a file that fits an entry in days. With 32 that is out of reach.
- **A loader that differs only in its signature part is never called the same file.** The program can read what stands in that part, so the answer says that something is different, and where to get the file again.
- **Lists, file names and GitHub's answers are only text.** The page never puts them in as HTML. Signs that turn the reading direction or control a terminal are shown as a mark.
- **No program is ever started.** The daily job fetches a few loaders on GitHub's computers, works out their fingerprints and deletes them.
- **No code of others** in the page or in the command. The command fetches with the `curl` of the system, only over https, and follows no redirect.
- **The job that publishes has no secret keys**, only the rights that each step needs, and every step of others is pinned to one exact version.

## What nobody can take away

A list is only as good as the people who keep it. If a maker's server was broken into and nobody has noticed, the list records the bad file. New entries are marked for seven days for that reason.

Somebody who makes two files himself, and gets the harmless one onto a list, could with very great effort (about 2^64 tries, years of work for dozens of graphics cards) give both the same 32 signs. The details show all 64 signs of your file, and a link leads to the entry with all 64.
