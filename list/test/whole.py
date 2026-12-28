#!/usr/bin/env python3
"""The whole builder with small made-up lists: states, days, poisoned entries, every brake, a list that does not answer, a report at once.
Everything happens in a temporary folder, without the internet.   python3 -I list/test/whole.py [--keep]"""
import calendar, hashlib, json, os, random, shutil, subprocess, sys, tempfile, time, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
BIN = os.path.join(ROOT, "target", "release", "knownfile-list")
T = tempfile.mkdtemp(prefix="kf-whole-")
ENV = dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null", GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.com", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.com")
fails = []


def fp(s):
    return hashlib.sha256(s.encode()).hexdigest()


def say(good, what):
    print(("  ok    " if good else "  FAULT ") + what)
    if not good:
        fails.append(what)


def git(d, *a, **k):
    return subprocess.run(["git", "-C", d, *a], check=True, capture_output=True, text=True, env=dict(ENV, **k)).stdout


class Repo:
    def __init__(self, name):
        self.d = os.path.join(T, "origin", name)
        os.makedirs(self.d)
        git(self.d, "init", "-q", "-b", "main")
        for k in ("uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"):
            git(self.d, "config", k, "true")

    def change(self, day, text, files):
        for p, c in files.items():
            q = os.path.join(self.d, p)
            if c is None:
                os.remove(q)
                continue
            os.makedirs(os.path.dirname(q), exist_ok=True)
            open(q, "w", encoding="utf-8", newline="").write(c)
        git(self.d, "add", "-A")
        d = day + "T12:00:00Z"
        git(self.d, "commit", "-q", "--allow-empty", "-m", text, GIT_AUTHOR_DATE=d, GIT_COMMITTER_DATE=d)


def wg(id_, ver, files, name=None, maker="Maker", words=True):
    """The files of one winget entry. files: [(arch, address, fingerprint)]"""
    p = id_.split(".")
    d = "manifests/%s/%s/%s/" % (p[0][0].lower(), "/".join(p), ver)
    head = "# made\r\nPackageIdentifier: %s\r\nPackageVersion: %s\r\n" % (id_, ver)
    o = {d + id_ + ".installer.yaml": head + "InstallerType: exe\r\nInstallers:\r\n" + "".join("- Architecture: %s\r\n  InstallerUrl: %s\r\n  InstallerSha256: %s\r\n" % (a, u, h.upper()) for a, u, h in files) + "ManifestType: installer\r\nManifestVersion: 1.10.0\r\n",
         d + id_ + ".yaml": head + "DefaultLocale: en-US\r\nManifestType: version\r\n"}
    if words:
        o[d + id_ + ".locale.en-US.yaml"] = head + "PackageLocale: en-US\r\nPublisher: %s\r\nPackageName: %s\r\nManifestType: defaultLocale\r\n" % (maker, name or p[-1])
    return o


def gone(files):
    return {k: None for k in files}


def cask(token, ver, sha, url="https://example.org/%s-#{version}.dmg"):
    return {"Casks/%s/%s.rb" % (token[0], token): 'cask "%s" do\n  version "%s"\n  sha256 "%s"\n\n  url "%s"\n  name "%s"\nend\n' % (token, ver, sha, url % token if "%s" in url else url, token.title())}


def scoop(token, ver, sha):
    return {"bucket/%s.json" % token: json.dumps({"version": ver, "url": "https://example.net/%s-%s.zip" % (token, ver), "hash": sha})}


# ---- the made-up lists
W = Repo("winget")
E = "https://example.com/"
base = {}
for i in range(120):  # a crowd, so that shares mean something
    base.update(wg("Crowd.App%d" % i, "1.0", [("x64", E + "app%d-1.0.exe" % i, fp("crowd%d" % i))]))
W.change("2025-01-10", "Crowd", base)
lost = wg("Gone.Tool", "1.0", [("x64", E + "gone-1.0.exe", fp("gone"))], "The Gone Tool", "Gone Ltd")
W.change("2026-05-01", "Gone.Tool", lost)
W.change("2026-06-01", "Remove Gone.Tool: contains malware", gone(lost))
one = wg("Fixed.Address", "1.0", [("x64", E + "Setup.exe", fp("fixed 1"))], "Fixed Address")
W.change("2026-10-01", "Fixed.Address 1.0", one)
W.change("2026-11-07", "New version: Good.Zip 26.06", wg("Good.Zip", "26.06", [("x64", E + "gz2606-x64.exe", fp("gz2606")), ("arm64", E + "gz2606-arm64.exe", fp("gz2606arm"))], "Good Zip", "Good"))
bad = wg("Pdf.Maker", "6.3.1", [("x64", E + "pdf-6.3.1.exe", fp("trojan"))], "PDF Maker")
W.change("2026-11-22", "New version: Pdf.Maker 6.3.1", bad)
W.change("2026-11-26", "Fix hash of Pdf.Maker: the file was a trojan", wg("Pdf.Maker", "6.3.1", [("x64", E + "pdf-6.3.1.exe", fp("pdf good"))], "PDF Maker"))
W.change("2026-12-01", "Fixed.Address 2.0", dict(gone(one), **wg("Fixed.Address", "2.0", [("x64", E + "Setup.exe", fp("fixed 2"))], "Fixed Address")))
W.change("2026-12-20", "Gone.Two", wg("Gone.Two", "1.0", [("x64", E + "gone2-1.0.exe", fp("gone2"))], "Gone Two"))
W.change("2026-12-23", "Remove Gone.Two (compromised download)", gone(wg("Gone.Two", "1.0", [])))
W.change("2026-12-24", "Twins", dict(wg("Twin.One", "7", [("x64", E + "twin-7.0.exe", fp("twin"))], "Twin One"), **wg("Twin.Two", "7", [("x64", E + "twin-7.0.exe", fp("twin"))], "Twin Two")))
# poison: hidden signs, HTML, a host that pretends, no fingerprint, tabs, a day of long ago
W.change("2026-12-25", "Poison", dict(wg("Evil.Name", "1.0", [("x64", "https://good.com@evil.example/<img src=x>\u202egpj.exe", fp("evil"))], "Good\u202e\u200b Zip<script>\\t\t", "A" * 500)))
W.change("2019-01-01", "New version, dated back", wg("Evil.Date", "1.0", [("x64", E + "date-1.0.exe", fp("dated back"))], "Dated Back"))
# a stranger takes the name of a program that has been there for long; a file name that says nothing
W.change("2026-12-25", "New package: stranger.Zip", wg("stranger.Zip", "0.1", [("x64", E + "zip-0.1-setup.exe", fp("stranger"))], "Good  ZIP"))
W.change("2026-12-25", "New package: Quick.Thing", wg("Quick.Thing", "1.1", [("x64", E + "1.1.zip", fp("quick"))], "Quick Thing"))
W.change("2026-12-26", "One without a fingerprint", {"manifests/n/No/Print/1/No.Print.installer.yaml": "PackageIdentifier: No.Print\nPackageVersion: 1\nInstallers:\n- Architecture: x64\n  InstallerSha256: nothing\n"})

C = Repo("cask")
C.change("2024-01-01", "crowd", {k: v for i in range(60) for k, v in cask("mac%d" % i, "1.0", fp("mac%d" % i)).items()})
C.change("2025-01-01", "whale 1", cask("whale", "1.0,55", fp("whale 1"), "https://example.org/whale-#{version.before_comma}-#{version.csv.second}.dmg"))
C.change("2025-06-01", "whale 2", cask("whale", "2.0", fp("whale 2")))
C.change("2026-12-10", "whale 2 again, other file", cask("whale", "2.0", fp("whale 2b")))
C.change("2026-12-11", "nocheck", {"Casks/c/chrome.rb": 'cask "chrome" do\n  version :latest\n  sha256 :no_check\n  url "https://example.org/c.dmg"\nend\n'})
S = {}
for b in ("Main", "Extras", "Versions", "Nonportable", "Games", "Java"):
    S[b] = Repo("scoop-" + b)
    S[b].change("2023-01-01", "crowd", {k: v for i in range(20) for k, v in scoop("%s%d" % (b.lower(), i), "1.0", fp(b + str(i))).items()})
S["Main"].change("2026-12-05", "whale, still the first file", scoop("whale", "2.0", fp("whale 2")))
S["Main"].change("2026-12-06", "broken", {"bucket/broken.json": "{"})


def copies(to):
    os.makedirs(to)
    for n in ["winget", "cask"] + ["scoop-" + b for b in S]:
        subprocess.run(["git", "clone", "-q", "--bare", "--single-branch"] + (["--filter=blob:none"] if n == "winget" else []) + ["file://" + os.path.join(T, "origin", n), os.path.join(to, n)], check=True, env=ENV)
    subprocess.run("git -C %s archive --prefix=winget-pkgs-1/ HEAD | gzip > %s" % (W.d, os.path.join(to, "winget.tgz")), shell=True, check=True, env=ENV)


def data(name, text):
    p = os.path.join(T, name)
    open(p, "w", encoding="utf-8").write(text)
    return p


REPORT = "\t".join([fp("trojan"), "2026-11-22", "2026-11-26", "winget", "Pdf.Maker", "6.3.1", "x64", "example.com", "PDF Maker", "Maker", "pdf-6.3.1.exe", "https://example.com/report/1"]) + "\n"
OWN = "\t".join([fp("loader"), "99", "2026-12-20", "2026-12-25", "loader", "Loader", "Loader Ltd", "example.com", "Loader.exe", "whole"]) + "\n"
FIXED = "".join("\t".join([fp("crowd%d" % i)[:32], "2025-01-10", "winget", "example.com", "App%d" % i]) + "\n" for i in range(20))
VISITOR = open(os.path.join(ROOT, "data", "visitor.tsv")).read()
F = {"read": data("read.tsv", "# none\n"), "own": data("own.tsv", OWN), "reports": data("reports.tsv", REPORT), "visitor": data("visitor.tsv", VISITOR), "fixed": data("fixed.tsv", FIXED), "log": data("log.tsv", "")}


def run(*a):
    r = subprocess.run([BIN, *a], capture_output=True, text=True)
    return r.returncode, r.stdout, r.stderr


def build(src, out, day="2026-12-28", **more):
    a = ["build", "--day", day, "--archive", src + "/winget.tgz", "--out", out, "--proposals", T + "/proposals.tsv", "--earlier", T + "/earlier.tsv", "--facts", T + "/facts.txt", "--remark", T + "/remark.txt"]
    for n in ["winget", "cask"] + ["scoop-" + b for b in S]:
        a += ["--" + n, src + "/" + n]
    for k in ("own", "reports", "visitor", "read"):
        a += ["--" + k, F[k]]
    for k, v in more.items():
        a += ["--" + k, v]
    return run(*a)


def check(out, *more, **f):
    f = dict(F, **f)
    return run("check", "--out", out, "--log", f["log"], "--fixed", f["fixed"], "--reports", f["reports"], "--remark", T + "/remark.txt", "--row", T + "/row.txt", "--small", *more)


def find(out, s):
    h = fp(s)
    return [l.split("\t") for l in open("%s/p/%s.txt" % (out, h[:3]), encoding="utf-8").read().split("\n")[1:] if l.startswith(h[3:32])]


def short(out, s):
    return [(l[1], l[2], l[3], l[4], l[5], l[6]) for l in find(out, s)]


try:
    src, A, B = T + "/copies", T + "/a", T + "/b"
    copies(src)
    c, _, e = build(src, A)
    say(c == 0, "the list is built")
    if c:
        print(e)
        raise SystemExit(1)
    now = json.load(open(A + "/now.json"))
    print("what is said")
    for s, want in {
        "gz2606": [("", "2026-11-07", "", "winget", "Good.Zip", "26.06")],
        "trojan": [("withdrawn", "2026-11-22", "2026-11-26", "winget", "Pdf.Maker", "6.3.1")],
        "pdf good": [("", "2026-11-26", "", "winget", "Pdf.Maker", "6.3.1")],
        "fixed 1": [("old", "2026-10-01", "2026-12-01", "winget", "Fixed.Address", "1.0")],
        "fixed 2": [("", "2026-12-01", "", "winget", "Fixed.Address", "2.0")],
        "gone": [("old", "2026-05-01", "2026-06-01", "winget", "Gone.Tool", "1.0")],
        "twin": [("", "2026-12-24", "", "winget", "Twin.One", "7"), ("", "2026-12-24", "", "winget", "Twin.Two", "7")],
        "whale 1": [("old", "2025-01-01", "2025-06-01", "cask", "whale", "1.0")],
        "whale 2": [("replaced", "2025-06-01", "2026-12-10", "cask", "whale", "2.0")],
        "whale 2b": [("", "2026-12-10", "", "cask", "whale", "2.0")],
        "loader": [("", "2026-12-20", "", "own", "loader", "")],
        "dated back": [("", "2026-12-25", "", "winget", "Evil.Date", "1.0")],
        "never seen": [],
    }.items():
        say(short(A, s) == want, "%s: %s" % (s, short(A, s)))
    say(find(A, "gone")[0][9] == "The Gone Tool" and "Gone Ltd" not in open(A + "/p/%s.txt" % fp("gone")[:3]).read(), "the name of a program that is gone was asked for, the maker stays out: %s" % find(A, "gone")[0][9])
    say(find(A, "whale 1")[0][11] == "whale-1.0-55.dmg", "address of a cask filled in: " + find(A, "whale 1")[0][11])
    ev = find(A, "evil")[0]
    say(ev[8] == "evil.example" and ev[9] == "Good Zip<script>\\t" and ev[10] == "" and ev[11] == "<img src=x>gpj.exe", "poisoned entry: real host, hidden signs gone, short: %s" % [ev[8], ev[9], ev[11]])
    n = hashlib.sha256(b"gz2606-x64.exe").hexdigest()
    say("%s\t%s\n" % (n[:16], fp("gz2606")[:32]) in open("%s/n/%s.txt" % (A, n[:3])).read(), "the file name leads to its entry")
    p = open(T + "/proposals.tsv").read()
    say(p.count("\n") == 1 and "Gone.Two" in p, "one removal of the last 60 days is proposed for reading (the older one and the known report are not)")

    e = open(T + "/earlier.tsv").read()
    say(e.count("\n") == 1 and "Gone.Tool" in e, "and the one of long ago stands in a list of its own")

    print("marks")
    say([l[10] for l in find(A, "stranger")] == ["maker"] and [l[10] for l in find(A, "gz2606")] == [""], "a stranger with the name of a known program is marked, the first one is not")
    say([(l[10], l[12][:49]) for l in find(A, "gone")] == [("said", "https://github.com/microsoft/winget-pkgs/commit/" + l[12][48]) for l in find(A, "gone")], "taken off by a change that speaks of a harmful program: %s" % find(A, "gone")[0][10:])
    say(find(A, "trojan")[0][10] == "" and find(A, "trojan")[0][12] == "https://example.com/report/1", "with a report it is taken off, no longer only 'said'")
    q = hashlib.sha256(b"1.1.zip").hexdigest()
    say(q[:16] not in open("%s/n/%s.txt" % (A, q[:3])).read(), "1.1.zip leads nowhere")
    F["read"] = data("read2.tsv", fp("gone") + "\t2026-12-28\thttps://example.com/nothing\n")
    build(src, B)
    say(find(B, "gone")[0][10:] == ["", "gone-1.0.exe", ""] and "Gone.Tool" not in open(T + "/earlier.tsv").read(), "a person has read it, there was nothing: the mark is gone")
    say(json.load(open(B + "/now.json"))["edition"] != now["edition"] and open(B + "/p/000.txt").read().split("\n")[0].split(" ")[3:] == ["2026-12-28", open(B + "/p/000.txt").read().split("\n")[0].split(" ")[4], json.load(open(B + "/now.json"))["edition"]], "another list of the same day has another edition, and every piece names it")
    F["read"] = data("read3.tsv", "nothing\n")
    c, _, e = build(src, B)
    say(c == 2 and "read.tsv" in e, "a mistake in read.tsv stops the job")
    F["read"] = data("read.tsv", "# none\n")

    print("brakes")
    build(src, B)
    c, row, e = check(A, "--twin", B)
    say(c == 0 and "\tpublished\t" in row, "a good list goes out: " + row.strip()[:150])
    HEAD = run("head")[1]
    good_row = row
    log = data("log1.tsv", HEAD + row.replace("2026-12-28\tpublished", "2026-12-27\tpublished"))
    say(check(A, "--twin", B, log=log)[0] == 0, "and again after a day without changes")

    def spoil(what, word, change, *more, **f):
        d = T + "/bad"
        shutil.rmtree(d, True)
        shutil.copytree(A, d)
        x = change(d)
        c, row, e = check(d, *more, **dict(f, **(x or {})))
        say(c == 3 and word in e and "\tstopped\t" in row, "%s -> %s" % (what, (e.strip().split("\n") or [""])[0][:170]))
        return row

    def edit(path, a, b):
        def f(d):
            s = open(d + path, encoding="utf-8").read()
            assert a in s, (path, a)
            open(d + path, "w", encoding="utf-8").write(s.replace(a, b, 1))
        return f

    P = "/p/%s.txt" % fp("gz2606")[:3]
    L = fp("gz2606")[3:32]
    spoil("a field too many", "form", edit(P, "Good Zip", "Good\tZip"))
    spoil("a hidden sign", "form", edit(P, "Good Zip", "Good\u202eZip"))
    spoil("a piece cut off", "cut off", lambda d: os.truncate(d + P, os.path.getsize(d + P) - 5))
    spoil("a line lost", "wrong number of lines", edit(P, L, "\n" + L))
    spoil("a piece of another place", "wrong first line", edit(P, "#knownfile 1 ", "#knownfile 1 f"))
    spoil("a piece missing", "form", lambda d: os.remove(d + "/p/abc.txt"))
    spoil("a piece of another edition of the same day", "editions", edit(P, " " + now["edition"], " 0000000f"))
    spoil("one sign changed after the building", "form: now.json", edit(P, "26.06", "26.07"))
    spoil("a name that leads nowhere", "leads nowhere", edit("/n/%s.txt" % n[:3], fp("gz2606")[:32], "0" * 32))
    B2 = T + "/b2"
    shutil.copytree(B, B2)
    edit(P, "26.06", "26.07")(B2)
    spoil("101 strange entries left out", "left out", edit("/now.json", '"left_out": 0', '"left_out": 101'))
    spoil("the second try gives other bytes", "twice", lambda d: None, "--twin", B2)
    spoil("an old fingerprint is missing", "fixed", lambda d: {"fixed": data("f2.tsv", FIXED + "\t".join([fp("not there")[:32], "2025-01-10", "winget", "example.com", "X"]) + "\n")})
    spoil("old fingerprints have other names", "say something else", lambda d: {"fixed": data("f3.tsv", FIXED.replace("\tApp", "\tOther"))})
    spoil("days made younger", "say something else", lambda d: {"fixed": data("f4.tsv", FIXED.replace("2025-01-10", "2024-01-10"))})
    spoil("no old fingerprints at all", "empty", lambda d: {"fixed": data("f5.tsv", "")})
    spoil("a report that did not arrive", "reports", lambda d: {"reports": data("r2.tsv", REPORT + REPORT.replace(fp("trojan"), fp("gz2606")))})
    c, _, e = check(A, reports=data("r3.tsv", "x\ty\n"))
    say(c == 2 and "reports.tsv" in e, "a mistake in reports.tsv -> " + e.strip()[:100])

    def with_log(f):
        r = good_row.rstrip("\n").split("\t")
        r[0] = "2026-12-27"
        f(r)
        return data("log2.tsv", HEAD + "\t".join(r) + "\n")

    def put(i, v):
        def f(r):
            r[i] = str(v)
        return f
    val = [float(x) for x in good_row.split("\t")[3:11]]
    spoil("2.5 % fewer in all", "less: all", lambda d: {"log": with_log(put(3, int(val[0] / 0.975)))})
    say(check(A, log=with_log(put(3, int(val[0] / 0.985))))[0] == 0, "1.5 % fewer in all may pass")
    spoil("winget lost a part, although the total is the same", "less: winget", lambda d: {"log": with_log(put(4, int(val[1] / 0.9)))})
    spoil("10,001 new ones in a day", "flood", lambda d: {"log": with_log(put(3, int(val[0] - 10001)))})
    spoil("1,001 exchanged under the same version", "exchanged", lambda d: {"log": with_log(put(8, int(val[5] - 1001)))})
    spoil("a list of yesterday after one of tomorrow", "older than", lambda d: {"log": with_log(put(0, "2026-12-29"))})
    d = T + "/bad"
    c, _, e = run("check", "--out", A, "--log", F["log"], "--fixed", F["fixed"], "--reports", F["reports"])
    say(c == 3 and "winget has only" in e, "without --small: far too few for a real list")

    # a piece that grows too big: 700 entries that do not pack well, all in one piece
    big = Repo("big")
    r = random.Random(1)
    big.change("2023-01-01", "x", {"bucket/x%d.json" % i: json.dumps({"version": "%d" % r.getrandbits(180), "url": "https://example.net/%x.zip" % r.getrandbits(500), "hash": "abc" + "%061x" % r.getrandbits(244)}) for i in range(700)})
    src2 = T + "/copies2"
    shutil.copytree(src, src2)
    shutil.rmtree(src2 + "/scoop-Java")
    subprocess.run(["git", "clone", "-q", "--bare", "file://" + big.d, src2 + "/scoop-Java"], check=True, env=ENV)
    build(src2, B)
    c, _, e = check(B)
    say(c == 3 and "size" in e, "a piece over 40 KB packed -> " + e.strip()[-90:])

    print("soft brakes open after three days with the same state")
    less = data("log3.tsv", HEAD + "\t".join(["2026-12-24", "published", "x"] + ["%d" % (v * 2 if i == 1 else v) for i, v in enumerate(val)] + ["-", "-", "-", ""]) + "\n")
    for k, day in enumerate(["2026-12-26", "2026-12-27", "2026-12-28"]):
        build(src, B, day)
        c, row, e = check(B, log=less)
        open(less, "a").write(row)
        if k == 0:  # a second try on the same day does not count as another day
            open(less, "a").write(row)
        say(c == (3 if k < 2 else 0), "%s: %s" % (day, row.split("\t")[1] + ", " + row.strip().split("\t")[-1][:120]))

    say(check(B, log=data("log4.tsv", "".join(open(less).readlines()[:-1]).replace("soft less", "HARD form")))[0] == 3, "days on which a hard brake held do not count")

    print("a list that does not answer")
    src3 = T + "/copies3"
    shutil.copytree(src, src3)
    shutil.rmtree(src3 + "/winget")
    os.remove(src3 + "/winget.tgz")
    c, _, e = build(src3, B)
    say(c == 2 and "no last list" in e, "without a last list: stop -> " + e.strip().split("\n")[-1][:110])
    W.change("2026-12-28", "one day later", wg("Good.Zip", "26.07", [("x64", E + "gz2607-x64.exe", fp("gz2607"))], "Good Zip", "Good"))
    C.change("2026-12-28", "one day later", cask("whale", "3.0", fp("whale 3")))
    shutil.rmtree(src3 + "/cask")
    subprocess.run(["git", "clone", "-q", "--bare", "file://" + C.d, src3 + "/cask"], check=True, env=ENV)
    c, _, e = build(src3, B, "2026-12-29", last=A, log=log)
    say(c == 0 and short(B, "gz2606") == short(A, "gz2606") and short(B, "whale 3") != [] and short(B, "gz2607") == [], "with the last list: winget as it was, Homebrew new")
    j = json.load(open(B + "/now.json"))
    c, row, e = check(B, log=log)
    say(c == 0 and "winget kept from 2026-12-26" in row and j["sources"]["winget"] == "2026-12-26" and j["sources"]["cask"] == "2026-12-28", "and it says so: " + row.strip().split("\t")[-1][:120])
    # the copy is there, but the archive is cut off or belongs to another change
    shutil.rmtree(src3 + "/winget", True)
    shutil.copytree(src + "/winget", src3 + "/winget")
    blob = open(src + "/winget.tgz", "rb").read()
    open(src3 + "/winget.tgz", "wb").write(blob[: len(blob) // 2])
    c, _, e = build(src3, B, "2026-12-29", last=A, log=log)
    say(c == 0 and "winget: FAILED" in e and short(B, "gz2606") == short(A, "gz2606"), "archive cut off: " + [l for l in e.split("\n") if "FAILED" in l][0][:120])
    # winget changes the form of its files
    W.change("2026-12-29", "new form", {os.path.relpath(os.path.join(r, f), W.d): open(os.path.join(r, f), encoding="utf-8").read().replace("InstallerSha256", "InstallerDigest") for r, _, fs in os.walk(W.d + "/manifests") for f in fs if f.endswith(".installer.yaml")})
    src4 = T + "/copies4"
    copies(src4)
    c, _, e = build(src4, B, "2026-12-29", last=A, log=log)
    say(c == 0 and "winget: FAILED" in e and short(B, "gz2606") == short(A, "gz2606"), "new form of winget: " + [l for l in e.split("\n") if "FAILED" in l][0][:120])

    print("a report at once, without reading the big lists")
    F["reports"] = data("r4.tsv", REPORT + "\t".join([fp("twin"), "2026-12-24", "2026-12-30", "winget", "Twin.One", "7", "x64", "example.com", "Twin One", "Maker", "twin-7.0.exe", "https://example.com/report/2"]) + "\n")
    c, _, e = run("patch", "--last", A, "--log", log, "--reports", F["reports"], "--read", F["read"], "--visitor", F["visitor"], "--out", B)
    say(c == 0 and short(B, "twin") == [("withdrawn", "2026-12-24", "2026-12-28", "winget", "Twin.One", "7")] and short(B, "gz2606") == short(A, "gz2606"), "the new report is in: %s" % short(B, "twin"))
    say(check(B)[0] == 0, "and the list passes the brakes")
    say(json.load(open(B + "/now.json"))["edition"] != now["edition"], "a page can tell its pieces from those before the report, although the day is the same")
    say(run("last", "--last", A, "--log", log)[0] == 0 and run("last", "--last", B, "--log", log)[0] == 2, "only the list that log.tsv names counts as the last one")

    print("the step of the workflow that looks for the last good list")
    yml = open(os.path.join(ROOT, "..", ".github", "workflows", "list.yml"), encoding="utf-8").read()
    step = yml[yml.index("- name: The last good list"):]
    step = step[step.index("run: |\n") + 7:]
    step = "".join(l[8:] + "\n" for l in step[: step.index("\n    - name:")].split("\n"))
    if shutil.which("jq") and shutil.which("unzip"):
        lab = T + "/step"
        os.makedirs(lab + "/list/data")
        os.makedirs(lab + "/list/target/release")
        os.makedirs(lab + "/bin")
        shutil.copy(log, lab + "/list/data/log.tsv")
        os.symlink(BIN, lab + "/list/target/release/knownfile-list")
        for n, d in (("good", A), ("other", B)):
            subprocess.run(["tar", "czf", lab + "/list.tgz", "-C", d, "."], check=True)
            with zipfile.ZipFile("%s/%s.zip" % (lab, n), "w") as z:
                z.write(lab + "/list.tgz", "list.tgz")
        open(lab + "/broken.zip", "wb").write(open(lab + "/good.zip", "rb").read()[:999])
        run_ = lambda branch="main", repo=1: {"head_branch": branch, "head_repository_id": repo, "repository_id": 1}
        # the newest first, as GitHub gives them: of a stranger, of another branch, broken, another list, the right one
        offered = [(9, "other", run_(repo=2)), (8, "other", run_(repo=2, branch="patch-1")), (7, "other", run_(branch="try")), (6, "broken", run_()), (5, "other", run_()), (4, "good", run_())]
        json.dump({"artifacts": [{"id": i, "expired": False, "workflow_run": r} for i, _, r in offered]}, open(lab + "/artifacts.json", "w"))
        for i, n, _ in offered:
            shutil.copy("%s/%s.zip" % (lab, n), "%s/%d.zip" % (lab, i))
        open(lab + "/bin/gh", "w").write('#!/bin/bash\nfor a; do case $a in */zip) i=${a%/zip}; i=${i##*/}; echo $i >> "$LAB/asked"; exec cat "$LAB/$i.zip" ;; esac; done\nexec jq -r "${@: -1}" "$LAB/artifacts.json"\n')
        os.chmod(lab + "/bin/gh", 0o755)
        env = dict(ENV, PATH=lab + "/bin:" + os.environ["PATH"], LAB=lab, R="a/b")
        r = subprocess.run(["bash", "-e", "-o", "pipefail", "-c", step], cwd=lab, env=env, capture_output=True, text=True)
        asked = open(lab + "/asked").read().split()
        say(r.returncode == 0 and json.load(open(lab + "/last/now.json"))["whole"] == now["whole"], "it goes on until it has the right one: " + r.stderr.strip().split("\n")[-1][:90])
        say(asked == ["6", "5", "4"], "and does not even load what strangers and other branches have put there: %s" % asked)
        json.dump({"artifacts": [{"id": 5, "expired": False, "workflow_run": run_()}]}, open(lab + "/artifacts.json", "w"))
        r = subprocess.run(["bash", "-e", "-o", "pipefail", "-c", step], cwd=lab, env=env, capture_output=True, text=True)
        say(r.returncode == 0 and not os.path.exists(lab + "/last") and "not there any more" in r.stdout, "only a wrong one is there: none is used")
    else:
        print("  left out: jq or unzip is missing")
    F["reports"] = data("r5.tsv", "# none\n")
    c, _, e = run("patch", "--last", B, "--log", log, "--reports", F["reports"], "--read", F["read"], "--visitor", F["visitor"], "--out", T + "/c")
    say(c == 2 and "not the one" in e, "a last list that log.tsv does not name is not used -> " + e.strip())
    log = data("log5.tsv", HEAD + check(B)[1])
    run("patch", "--last", B, "--log", log, "--reports", F["reports"], "--read", F["read"], "--visitor", F["visitor"], "--out", T + "/c")
    say(short(T + "/c", "twin") == [], "a report taken back: the entry is out at once and comes back with the next full run")
finally:
    if "--keep" in sys.argv:
        print(T)
    else:
        shutil.rmtree(T, True)
print("ALL GOOD" if not fails else "%d FAULTS" % len(fails))
sys.exit(bool(fails))
