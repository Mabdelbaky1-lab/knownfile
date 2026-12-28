#!/usr/bin/env python3
"""Makes the made-up part of samples/: small files and a small list that knows some of them.
None of the files is a program: they are short texts, some with the first letters of a program in front.

  python3 -I samples/make.py            writes samples/files, samples/list, samples/expected.tsv again (same bytes each time)
  python3 -I samples/make.py names DIR  writes the files into DIR under their real names, for a try by hand (not on Windows: two names are not allowed there)
"""
import hashlib, json, os, re, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
DAY = "2026-12-28"
MZ, ELF = b"MZ\x90\x00", b"\x7fELF\x02\x01\x01\x00"
RLO = "\u202e"


def tidy(name):
    """The same rule as page, command and list: small letters, without " (1)" and " - Copy"."""
    n = re.sub("[\x00-\x1f\x7f-\x9f\u200e\u200f\u202a-\u202e\u2066-\u2069]", "\ufffd", name).lower()
    end = r"(?=(\.tar)?\.[a-z0-9]+$)"
    return re.sub(r"\s*\(\d+\)" + end, "", re.sub(r" - (copy|نسخة)" + end, "", n)).strip()


def sha(b):
    return hashlib.sha256(b).hexdigest()


def body(first, text):
    return first + ("KnownFile sample. Not a program. " + text + "\n").encode()


# number, name, content, answer on 28 December 2026, list entries (state, day, day of state, list, id, version, computer, host, program, mark, file, report), remark
E = lambda state, day, sday, src, id, ver, arch, host, prog, mark, file, link="": [state, day, sday, src, id, ver, arch, host, prog, mark, file, link]
HELLO = lambda state, day, sday, ver, file, link="": E(state, day, sday, "winget", "SampleMaker.HelloTool", ver, "x64", "example.com", "Hello Tool", "", file, link)
S = [
    (1, "HelloTool-2.4.1-setup.exe", body(MZ, "Hello Tool 2.4.1"), "known", [HELLO("", "2026-11-07", "", "2.4.1", "HelloTool-2.4.1-setup.exe")], "on the list for weeks"),
    (2, "HelloTool-2.5.0-setup.exe", body(MZ, "Hello Tool 2.5.0"), "fresh", [HELLO("", "2026-12-22", "", "2.5.0", "HelloTool-2.5.0-setup.exe")], "came in 6 days ago"),
    (3, "HelloTool-2.4.9-setup.exe", body(MZ, "Hello Tool 2.4.9"), "known", [HELLO("", "2026-12-21", "", "2.4.9", "HelloTool-2.4.9-setup.exe")], "came in 7 days ago"),
    (4, "HelloTool-1.0.0-setup.exe", body(MZ, "Hello Tool 1.0.0"), "old", [HELLO("old", "2024-02-29", "2025-03-01", "1.0.0", "HelloTool-1.0.0-setup.exe")], "gone from the list, no warning"),
    (5, "HelloTool-2.0.0-setup.exe", body(MZ, "Hello Tool 2.0.0, first file"), "replaced", [HELLO("replaced", "2026-03-02", "2026-03-09", "2.0.0", "HelloTool-2.0.0-setup.exe")], "another file took its place"),
    (6, "HelloTool-2.0.0-setup.exe", body(MZ, "Hello Tool 2.0.0, second file"), "known", [HELLO("", "2026-03-09", "", "2.0.0", "HelloTool-2.0.0-setup.exe")], "the file that took the place of number 5"),
    (7, "HelloTool-2.2.0-setup.exe", body(MZ, "Hello Tool 2.2.0"), "withdrawn", [HELLO("withdrawn", "2026-06-01", "2026-06-05", "2.2.0", "HelloTool-2.2.0-setup.exe", "https://example.com/report")], "taken off after a report"),
    (8, "SampleLoader.exe", body(MZ, "Sample Loader"), "known", [E("", "2026-12-28", "", "own", "sample-loader", "", "", "example.com", "Sample Loader", "", "SampleLoader.exe")], "own fetch: never 'fresh', although it is of today"),
    (9, "Hello-3.1-arm64.dmg", body(b"", "Hello for the Mac 3.1"), "known", [E("", "2026-10-02", "", "cask", "hello-mac", "3.1", "arm", "example.org", "Hello for the Mac", "", "Hello-3.1-arm64.dmg")], "a file for the Mac"),
    (10, "hello-cli-0.9.zip", body(b"PK\x03\x04", "hello-cli 0.9"), "known", [E("", "2025-05-05", "", "scoop-Main", "hello-cli", "0.9", "64bit", "github.com", "hello-cli", "", "hello-cli-0.9.zip")], "Scoop has no program name: the short name stands there"),
    (11, "TwinSetup-7.0.exe", body(MZ, "Twin 7.0"), "known", [E("", "2026-08-08", "", "winget", "SampleMaker.Twin", "7.0", "x64", "example.com", "Twin", "", "TwinSetup-7.0.exe"), E("", "2026-09-09", "", "winget", "SampleMaker.Twin.Pro", "7.0", "x64", "example.com", "Twin Pro", "", "TwinSetup-7.0.exe")], "one fingerprint, two programs: two lines, name both"),
    (12, "HelloTool-2.4.1-setup.exe", body(MZ, "somebody changed Hello Tool 2.4.1"), "nameclue", [], "right name, other content"),
    (13, "HelloTool-2.4.1-setup (1).exe", body(MZ, "changed, second download"), "nameclue", [], "the browser's (1) does not count"),
    (14, "hellotool-2.4.1-SETUP - Copy.exe", body(MZ, "changed, copied"), "nameclue", [], "' - Copy' and big letters do not count"),
    (15, "Whale.dmg", body(b"", "Whale, the version of the list"), "known", [E("", "2026-07-01", "", "cask", "whale", "5.2", "", "example.org", "Whale", "", "Whale.dmg")], "a name without a number"),
    (16, "Whale.dmg", body(b"", "Whale, another version"), "unknown", [], "same name without a number: unknown, with the sentence about the name"),
    (17, "SomethingNobodyKnows-1.2.3.exe", body(MZ, "unknown"), "unknown", [], "on no list"),
    (18, "tool-without-ending", body(ELF, "Linux program without an ending"), "unknown", [], "the first bytes say that it is a program"),
    (19, "ChromeSetup.exe", body(MZ, "loader made for a visitor"), "visitor", [], "name of a loader that is made anew for each visitor"),
    (20, "invoice.pdf.exe", body(MZ, "two endings"), "disguised", [], "two endings"),
    (21, "paper.pdf", body(MZ, "a program with the ending of a paper"), "disguised", [], "program inside, ending of a paper"),
    (22, "photo" + RLO + "gnp.exe", body(MZ, "a sign turns the name around"), "disguised", [], "U+202E in the name: show it as a mark"),
    (23, "install.bat", body(b"", "rem a script"), "script", [], ""),
    (24, "notes.txt", body(b"", "only a text"), "noprogram", [], ""),
    (25, "HelloTool-2.4.1-empty.exe", b"", "empty", [], "0 bytes"),
    (26, "HelloTool-2.6.0-setup.exe.crdownload", body(MZ, "half a download"), "unfinished", [], ""),
    (27, "<img src=x onerror=alert(1)>.exe", body(MZ, "a name that would like to be HTML"), "unknown", [], "shown as text, nothing runs"),
    (28, "PieceMissing-1.0.exe", body(MZ, "its piece is not there"), "listfail", [], "the piece is not there (404)"),
    (29, "PieceCutOff-1.0.exe", body(MZ, "its piece ends too early"), "listfail", [HELLO("", "2026-01-01", "", "9.9", "PieceCutOff-1.0.exe")], "the piece has fewer lines than its first line says"),
    (30, "PieceOfAnother-1.0.exe", body(MZ, "its piece belongs to another place"), "listfail", [], "the first line names another piece"),
    (31, "invoice-2026.pdf.exe", body(MZ, "Remote Help 9.6"), "disguised", [E("", "2026-09-01", "", "winget", "SampleMaker.RemoteHelp", "9.6", "x64", "example.com", "Remote Help", "", "RemoteHelp-9.6.exe")], "on the list, but dressed as a paper: the name is the lie"),
    (32, "holiday" + RLO + "gpj.exe", body(MZ, "Remote Help 9.5"), "disguised", [E("old", "2026-07-01", "2026-09-01", "winget", "SampleMaker.RemoteHelp", "9.5", "x64", "example.com", "Remote Help", "", "RemoteHelp-9.5.exe")], "the same with a sign that turns the name around"),
    (33, "contract.pdf", body(MZ, "Remote Help 9.7"), "disguised", [E("", "2026-12-26", "", "winget", "SampleMaker.RemoteHelp", "9.7", "x64", "example.com", "Remote Help", "", "RemoteHelp-9.7.exe")], "the same with the ending of a paper"),
    (34, "\u062f\u0639\u0648\u0629 \u0632\u0641\u0627\u0641.pdf.apk", body(b"PK\x03\x04", "an app for phones"), "disguised", [], "an app for phones that is dressed as a wedding invitation"),
    (35, "TwinSetup-8.0.exe", body(MZ, "Twin of another maker"), "known", [E("", "2026-10-10", "", "winget", "stranger.Twin", "8.0", "x64", "example.org", "Twin", "maker", "TwinSetup-8.0.exe")], "an older entry of another maker has the same name: gold"),
    (36, "HelloTool-0.9.0-setup.exe", body(MZ, "Hello Tool 0.9.0"), "old", [E("old", "2024-01-05", "2024-01-09", "winget", "SampleMaker.HelloTool", "0.9.0", "x64", "example.com", "Hello Tool", "said", "HelloTool-0.9.0-setup.exe", "https://example.com/change")], "the change that took it off speaks of a harmful program: gold"),
    (37, "hello-install-1.2.0.sh", body(b"#!/bin/sh\n", "a script on the list"), "known", [E("", "2026-04-04", "", "winget", "SampleMaker.HelloScript", "1.2.0", "", "example.com", "Hello Script", "", "hello-install-1.2.0.sh")], "some scripts are on a list"),
    (38, "hello-install-1.2.0.sh", body(b"#!/bin/sh\n", "somebody changed the script"), "nameclue", [], "and then a changed one is noticed"),
    (39, "report.msc", body(b"<?xml ", "opens the management console"), "script", [], "no program, but it can start one"),
    (40, "orders.docm", body(b"PK\x03\x04", "a paper that can hold a program"), "script", [], "macros"),
    (41, "little-game-1.2.apk", body(b"PK\x03\x04", "a little game for phones"), "unknown", [], "the lists hold no apps for phones"),
]


def loader(note):
    """The outside of a Windows program without any code, with a made-up signature part that ends with `note`. Gives the file and its fingerprint without that part."""
    note = note.encode().ljust(64, b"\0")
    head = bytearray(b"MZ".ljust(60, b"\0") + (64).to_bytes(4, "little") + b"PE\0\0" + b"\x4c\x01" + bytes(18) + b"\x0b\x01" + bytes(94))
    head[64 + 24 + 92:64 + 24 + 96] = (16).to_bytes(4, "little")
    head += bytes(128)
    front = bytes(head) + b"KnownFile sample. Not a program.\n".ljust(5000 - len(head), b" ")
    sign = (8 + 64 + 64).to_bytes(4, "little") + b"\0\x02\x02\0" + b"made-up signature".ljust(64, b"\0") + note
    e = 64 + 24 + 96 + 32
    b = bytearray(front + sign)
    b[e:e + 8] = len(front).to_bytes(4, "little") + len(sign).to_bytes(4, "little")
    c = 64 + 24 + 64
    return bytes(b), sha(bytes(b[:c]) + bytes(b[c + 4:e]) + bytes(b[e + 8:len(front)]))


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(text if isinstance(text, bytes) else text.encode())


def main():
    pieces, names, seen = {}, {}, {}
    for n, name, data, answer, entries, _ in S:
        h = sha(data)
        assert h not in seen, n
        seen[h] = n
        if data:
            pieces.setdefault(h[:3], [])
        k = sha(tidy(name).encode())
        names.setdefault(k[:3], {})
        for e in entries:
            pieces[h[:3]].append("\t".join([h[3:32]] + e))
        # A name leads to one entry only, the newest one that is still on the list
        for e in entries:
            if e[0] == "" and answer != "listfail":
                q = sha(tidy(e[10]).encode())
                old = names.setdefault(q[:3], {}).get(q[:16])
                if not old or e[1] > old[0]:
                    names[q[:3]][q[:16]] = (e[1], h[:32])
    # Some lines of other files, so that a piece is not only one line
    for p in list(pieces):
        for i in range(6):
            h = p + sha(("neighbour %s %d" % (p, i)).encode())[3:]
            pieces[p].append("\t".join([h[3:32]] + E("", "2025-0%d-1%d" % (i + 1, i), "", "winget", "Neighbour.App%d" % i, "%d.0" % i, "x86", "example.net", "Neighbour %d" % i, "", "neighbour-%s-%d.0.exe" % (p, i))))
    # A loader that is made anew for each visitor: known by its fingerprint without the signature part
    a, part = loader("visitor 1")
    b, same = loader("visitor 2")
    assert part == same and sha(a) != sha(b)
    for h in (sha(a), sha(b), part):
        pieces.setdefault(h[:3], [])
    pieces[part[:3]].append("\t".join([part[3:32]] + E("", "2026-12-01", "", "own-part", "visitor-loader", "", "", "example.com", "Visitor Loader", "", "VisitorLoader.exe")))
    write(os.path.join(HERE, "part", "1.bin"), a)
    write(os.path.join(HERE, "part", "2.bin"), b)
    write(os.path.join(HERE, "part", "expected.tsv"), "#file\tname\tfingerprint\twithout the signature part\n" + "".join("%d.bin\tVisitorLoader.exe\t%s\t%s\n" % (i, sha(x), part) for i, x in ((1, a), (2, b))))
    root = os.path.join(HERE, "list", "v1")
    # Two lists of one day have different editions. Here it is worked out from the lines and names; any 8 signs would do.
    edition = sha(json.dumps([pieces, {k: sorted(v.items()) for k, v in names.items()}], sort_keys=True).encode())[:8]
    shutil.rmtree(os.path.join(HERE, "list"), True)
    shutil.rmtree(os.path.join(HERE, "files"), True)
    whole = hashlib.sha256()
    by = {n: sha(d)[:3] for n, _, d, _, _, _ in S}
    lines = 0
    for p in sorted(pieces):
        body_ = sorted(pieces[p], key=lambda l: l.split("\t")[0])
        lines += len(body_)
        text = "#knownfile 1 %s %s %d %s\n" % (p, DAY, len(body_), edition) + "".join(l + "\n" for l in body_)
        whole.update(text.encode())
        if p == by[28]:
            continue
        if p == by[29]:
            text = text[: text.rindex("\n", 0, -1) - 20]
        if p == by[30]:
            text = text.replace("#knownfile 1 " + p, "#knownfile 1 " + ("fff" if p != "fff" else "000"), 1)
        write(os.path.join(root, "p", p + ".txt"), text)
    for p in sorted(names):
        L = ["%s\t%s" % (k, v[1]) for k, v in sorted(names[p].items())]
        text = "#knownfile 1 n/%s %s %d %s\n" % (p, DAY, len(L), edition) + "".join(l + "\n" for l in L)
        whole.update(text.encode())
        write(os.path.join(root, "n", p + ".txt"), text)
    visitor = "#knownfile 1 visitor %s 6 %s\n" % (DAY, edition) + "".join("\t".join(r) + "\n" for r in [
        ("chromesetup.exe", "Google Chrome", "Google LLC", DAY, "www.google.com"),
        ("dropboxinstaller.exe", "Dropbox", "Dropbox, Inc", DAY, "www.dropbox.com"),
        ("firefox *.dmg", "Mozilla Firefox", "", DAY, "www.firefox.com"),
        ("firefox installer.exe", "Mozilla Firefox", "Mozilla Corporation", DAY, "www.firefox.com"),
        ("firefox setup *.exe", "Mozilla Firefox", "Mozilla Corporation", DAY, "www.firefox.com"),
        ("operasetup.exe", "Opera", "Opera Norway AS", DAY, "www.opera.com")])
    whole.update(visitor.encode())
    write(os.path.join(root, "visitor.tsv"), visitor)
    now = {"form": 1, "day": DAY, "earliest": "2026-12-26", "edition": edition, "name_signs": 3, "fingerprints": len({(p, l.split("\t")[0]) for p in pieces for l in pieces[p]}), "lines": lines,
           "names": sum(map(len, names.values())), "sources": {"winget": DAY, "cask": DAY, "scoop": DAY, "own": DAY}, "whole": whole.hexdigest()}
    write(os.path.join(root, "now.json"), json.dumps(now, indent=1) + "\n")
    out = "#file\tname (JSON)\tanswer on %s\tfingerprint\tremark\n" % DAY
    for n, name, data, answer, _, remark in S:
        write(os.path.join(HERE, "files", "%02d.bin" % n), data)
        out += "%02d.bin\t%s\t%s\t%s\t%s\n" % (n, json.dumps(name), answer, sha(data), remark)
    write(os.path.join(HERE, "expected.tsv"), out)
    t = "#name (JSON)\ttidied (JSON)\tfirst 16 signs of SHA-256\n"
    for name in [s[1] for s in S] + ["7z2606-x64.exe", "7z2606-x64 (1).exe", "7z2606-x64(12).exe", "Setup - نسخة.exe", "a (1).tar.gz", "ÄPFEL-1.0.EXE", " x.exe ", "tab\there.exe"]:
        t += "%s\t%s\t%s\n" % (json.dumps(name), json.dumps(tidy(name)), sha(tidy(name).encode())[:16])
    write(os.path.join(HERE, "names.tsv"), t)
    print(len(S), "files,", len(pieces), "pieces,", len(names), "name pieces")


if len(sys.argv) == 3 and sys.argv[1] == "names":
    for n, name, data, _, _, _ in S:
        d = os.path.join(sys.argv[2], "%02d" % n)
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, name), "wb").write(data)
else:
    main()
