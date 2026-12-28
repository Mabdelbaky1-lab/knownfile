#!/usr/bin/env python3
"""Do the tests notice a fault? Puts one fault after the other into a copy of the builder and expects red.   python3 -I list/test/faults.py"""
import os, shutil, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
FAULTS = [  # file, what stands there, what comes instead, what it would mean
    ("timeline.rs", "if c.day - e > BREAK {", "if false {", "a file that comes back after a month keeps its old day"),
    ("timeline.rs", "*c >= ci && *p != print", "*p != print", "a file that was there before counts as the one that took the place"),
    ("timeline.rs", "len() < ROLLING", "len() < 99", "test versions of every day are called replaced"),
    ("timeline.rs", "t.since = c.day;", "", "the day is not set anew"),
    ("git.rs", "last = last.max(t);", "last = t;", "a change can be dated back"),
    ("git.rs", "if t <= now {", "if true {", "a change of tomorrow makes all later ones young for ever"),
    ("text.rs", "a.rsplit('@')", "a.split('@')", "good.com@bad.com is shown as good.com"),
    ("text.rs", ".filter(|&c| !hidden(c))", "", "hidden signs get into the list"),
    ("lists.rs", "if shut {\n            continue;", "if false {\n            continue;", "'version' inside livecheck counts"),
    ("lists.rs", "at == column", "at >= column", "an inner 'Architecture' counts"),
    ("join.rs", "today - r.sday <= 30", "today - r.sday <= -1", "a file that one list has just replaced is called known"),
    ("join.rs", "if families.len() > 3 {", "if false {", "client.exe leads to somebody"),
    ("join.rs", ".min_by_key(|l| (l.day, family(l)))", ".max_by_key(|l| (l.day, family(l)))", "a stolen file name leads to the thief"),
    ("join.rs", 'l.state == "withdrawn");\n    } else if', 'l.state != "withdrawn");\n    } else if', "a report is ignored"),
    ("join.rs", "l.list != \"own-part\" && ", "", "(no test: only for size)"),
    ("own.rs", "want == is ||", "true ||", "any signer is good"),
    ("own.rs", "if !same_signer(&l.signer, s) {", "if false && !same_signer(&l.signer, s) {", "nobody looks at the signer"),
    ("own.rs", "accept(l, &p, &signer(&f).map_err(|e| e.to_string()), first.as_ref())?;", "", "nobody looks at anything"),
    ("join.rs", "*p != own && *there &&", "false &&", "a stranger with the name of a well-known program is not marked"),
    ("join.rs", "&& !says_nothing(&l.file) ", "", "1.1.zip leads to some program"),
    ("join.rs", 'v.retain(|l| l.mark == "said");', "", "a change that speaks of a harmful program is not heard"),
    ("join.rs", 'hex(&edition.end())[..8].to_string()', '"00000000".to_string()', "two lists of one day look the same"),
    ("own.rs", "u.add(&b[..k]);", "", "the fingerprint without the signature part is wrong"),
    ("brakes.rs", "if a.row.n[i] < last.n[i] * SHARE {", "if false {", "a list that has lost a part goes out"),
    ("brakes.rs", '&& !r.rest.contains("HARD") ', "", "days with a hard brake would count"),
    ("brakes.rs", "if now.get(\"whole\").text() != whole {", "if false {", "one changed sign is not noticed"),
    ("brakes.rs", "if k > PACKED {", "if false {", "a piece may grow without end"),
    ("brakes.rs", "if left_out > LEFT_OUT {", "if false {", "a list with many strange entries goes out"),
    ("join.rs", "        good\n    });\n    let left_out", "        true\n    });\n    let left_out", "a strange entry gets into the list"),
    ("timeline.rs", "!i.arch.is_empty() && ", "", "a comma without a word behind it"),
    ("main.rs", "if whole != want {", "if false {", "a false last list is used"),
    ("sources.rs", "if bad * 100 > of {", "if false {", "a new form of winget empties the list"),
    ("sources.rs", "if found != at.len() {", "if false {", "(no test of its own: archive of another change)"),
]
T = tempfile.mkdtemp(prefix="kf-faults-")
bad = 0
try:
    for d in ("core", "samples", "list", ".github"):
        shutil.copytree(os.path.join(ROOT, d), os.path.join(T, d), ignore=shutil.ignore_patterns("target", "dist", "trial"))
    L = os.path.join(T, "list")

    def red():
        env = dict(os.environ, CARGO_TERM_COLOR="never")
        if subprocess.run(["cargo", "test", "--offline", "-q"], cwd=L, env=env, capture_output=True).returncode:
            return "cargo test"
        if subprocess.run(["cargo", "build", "--release", "--offline", "-q"], cwd=L, env=env, capture_output=True).returncode:
            return "does not build"
        if subprocess.run([sys.executable, "-I", "test/whole.py"], cwd=L, env=env, capture_output=True).returncode:
            return "whole.py"

    r = red()
    print("without a fault:", r or "green")
    bad += bool(r)
    for f, a, b, what in FAULTS:
        if len(sys.argv) > 1 and sys.argv[1] not in what:  # only one: python3 -I list/test/faults.py WORDS
            continue
        p = os.path.join(L, "src", f)
        s = open(p, encoding="utf-8").read()
        assert s.count(a) >= 1, (f, a)
        open(p, "w", encoding="utf-8").write(s.replace(a, b, 1))
        r = red()
        open(p, "w", encoding="utf-8").write(s)
        good = bool(r) and r != "does not build" or what.startswith("(")
        bad += not good
        print("%s %-14s %-11s %s" % ("  ok   " if good else "  MISSED", r or "green", f, what), flush=True)
finally:
    shutil.rmtree(T, True)
print("ALL FAULTS SEEN" if not bad else "%d NOT SEEN" % bad)
sys.exit(bool(bad))
