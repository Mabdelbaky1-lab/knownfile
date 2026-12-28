#!/usr/bin/env python3
"""The last step of the daily job (record.sh) with a made-up GitHub: a folder as the other side, and a small stand-in for `gh`."""
import os, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = tempfile.mkdtemp(prefix="kf-record-")
ENV = dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null", GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.com", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.com", R="o/p", RUN="https://example.com/run", GH_TOKEN="x")
bad = 0


def sh(c, d=T, **k):
    return subprocess.run(c, shell=True, cwd=d, env=dict(ENV, **k), capture_output=True, text=True)


def say(good, what):
    global bad
    bad += not good
    print(("  ok    " if good else "  FAULT ") + what)


try:
    os.makedirs(T + "/bin")
    open(T + "/bin/gh", "w").write('#!/bin/bash\n[ "$2" = list ] && { cat "$T/open" 2>/dev/null; exit 0; }\nprintf "%s " "$@" >> "$T/gh.txt"; echo >> "$T/gh.txt"\nwhile [ $# -gt 0 ]; do [ "$1" = --body-file ] && cp "$2" "$T/body.txt"; shift; done\n')
    os.chmod(T + "/bin/gh", 0o755)
    ENV.update(PATH=T + "/bin:" + ENV["PATH"], T=T)
    sh("git init -q --bare -b main origin.git; git clone -q origin.git a; cd a; mkdir -p list; cp -r %s/data %s/record.sh list/; printf '#head\\n' > list/data/log.tsv; git add -A; git commit -qm start; git push -q origin HEAD:main; cd ..; git clone -q origin.git b" % (HERE, HERE))
    GOOD = "2026-12-28\tpublished\t" + "a" * 64 + "\t1\t1\t1\t1\t1\t1\t1\t1\t2026-12-28\t2026-12-28\t2026-12-28\t"

    def play(row, open_="", published="success", between="", remarks=""):
        for x in ("a/out", "a/own"):
            shutil.rmtree(T + "/" + x, True)
        for x in ("gh.txt", "body.txt"):
            if os.path.exists(T + "/" + x):
                os.remove(T + "/" + x)
        sh("git fetch -q; git reset -q --hard origin/main", T + "/a")
        os.makedirs(T + "/a/out")
        os.makedirs(T + "/a/own")
        open(T + "/a/out/day.txt", "w").write("2026-12-28\n")
        open(T + "/a/out/remarks.txt", "w").write(remarks)
        if row is not None:
            open(T + "/a/out/row.txt", "w").write(row + "\n")
        for f in ("own.tsv", "visitor.tsv"):
            shutil.copy(HERE + "/data/" + f, T + "/a/own/" + f)
        open(T + "/a/own/own.tsv", "a").write("# new\n")
        open(T + "/open", "w").write(open_)
        if between:
            sh(between, T + "/b")
        r = sh("bash list/record.sh", T + "/a", PUBLISHED=published)
        gh = open(T + "/gh.txt").read() if os.path.exists(T + "/gh.txt") else ""
        log = sh("git show main:list/data/log.tsv", T + "/origin.git").stdout.rstrip("\n").split("\n")
        return r.returncode, log[-1].split("\t"), gh, open(T + "/body.txt").read() if os.path.exists(T + "/body.txt") else "", r.stderr

    c, l, gh, _, e = play(GOOD)
    say(c == 0 and l[1] == "published" and gh == "" and "# new" in sh("git show main:list/data/own.tsv", T + "/origin.git").stdout, "a good day: one line, own.tsv kept, no issue " + e)
    c, l, gh, _, _ = play(GOOD, "7")
    say(c == 0 and gh.startswith("issue close 7"), "good again: the issue is closed: " + gh.strip())
    c, l, gh, body, _ = play(GOOD.replace("published", "stopped") + "soft less: `x` ~~~~ @somebody")
    say(c == 1 and l[1] == "stopped" and "issue create" in gh and body.count("~~~~") == 2 and "`x`" not in body, "stopped: red, an issue, and foreign text cannot leave its box")
    c, l, gh, _, _ = play(GOOD.replace("published", "stopped") + "soft", "7")
    say(c == 1 and "comment 7" in gh and "create" not in gh, "still stopped on a Monday: a comment, no second issue")
    c, l, gh, _, _ = play(None, "", "skipped")
    say(c == 1 and len(l) == 15 and l[1] == "stopped" and "broke down" in l[14] and "create" in gh, "the builder broke down: a line all the same: " + l[14])
    c, l, gh, _, _ = play(GOOD, "", "failure")
    say(c == 1 and l[1] == "stopped" and "could not be put out" in l[14] and l[2] == "a" * 64, "the page could not be put out: " + l[14])
    c, l, gh, _, _ = play(GOOD + "winget kept from 2026-12-20: no copy")
    say(c == 0 and l[1] == "published" and "create" in gh, "one list did not answer: the list goes out, and an issue says so")
    c, l, gh, _, e = play(GOOD, between="git pull -q; echo x > other; git add -A; git commit -qm other; git push -q origin HEAD:main")
    n = sh("git log --oneline main | wc -l", T + "/origin.git").stdout.strip()
    say(c == 0 and l[1] == "published" and sh("git show main:other", T + "/origin.git").stdout == "x\n", "somebody changed main in the meantime: both are there (%s changes)" % n)
finally:
    shutil.rmtree(T, True)
print("ALL GOOD" if not bad else "%d FAULTS" % bad)
sys.exit(bool(bad))
