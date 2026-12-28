#!/bin/bash
# Checks everything, in about a minute: ./check.sh
# Needs Rust with the target wasm32-unknown-unknown, Node 22 or newer, Python 3. The page is tried in Chrome if there is one.
#   ./check.sh fast      without the browser
#   ./check.sh NAME      only one part: words, core, list, build, command, same, page, browser
# Each part writes its log into target/check. The exit code is 0 only if every part that ran was right.
cd "$(dirname "$0")" || exit 2
root=$PWD logs=$PWD/target/check only=${1:-all}
mkdir -p "$logs"; rm -f "$logs"/*
export CARGO_TERM_COLOR=never PYTHONDONTWRITEBYTECODE=1
exe=; case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) exe=.exe ;; esac
program=$root/cli/target/release/knownfile$exe
python=python3; command -v python3 >/dev/null || python=python
chrome=${CHROME_BIN:-}
for c in "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" /usr/bin/google-chrome "/c/Program Files/Google/Chrome/Application/chrome.exe"; do [ -z "$chrome" ] && [ -x "$c" ] && chrome=$c; done

words()   { node tests/words.mjs && node tests/pages.mjs; }   # looks at page/words-page.js too
core()    { (cd core && cargo test --locked && cargo clippy --locked -- -D warnings); }
list()    { # the list is only made on Linux and tried on the Mac
  [ -z "$exe" ] || { echo "not on Windows"; return 77; }
  (cd list && cargo test --locked && cargo build --release --locked && "$python" -I test/whole.py && "$python" -I test/record.py && cargo clippy --locked -- -D warnings) && "$python" -I samples/make.py && git diff --stat --exit-code -- samples
}
build()   { (cd core && ./build.sh && cargo build --locked --release --example ask && node tests/module.js) && (cd cli && cargo fmt --check && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings && cargo build --release --locked); }
command_() { node tests/command.mjs "$program"; }
same()    { node tests/same_words.mjs "$program"; }
page()    { node page/build.mjs; }
browser() { [ -n "$chrome" ] || { echo "no Chrome here"; return 77; }; CHROME_BIN=$chrome node page/test/run.mjs chrome; }

failed=0 names=() pids=()
start() { # name, function
  case $only in all|"$1") ;; fast) [ "$1" = browser ] && return ;; *) return ;; esac
  ( SECONDS=0; "$2" >"$logs/$1.log" 2>&1; code=$?; echo "$code $SECONDS" >"$logs/$1.end" ) &
  names+=("$1"); pids+=($!)
}
finish() { # waits for all parts, but not for the one that is named: it takes longest and goes on beside the others
  local i code time still=() still_pids=()
  for i in "${!names[@]}"; do
    if [ "${names[$i]}" = "${1:-}" ]; then still=("$1"); still_pids=("${pids[$i]}"); continue; fi
    wait "${pids[$i]}"; read -r code time <"$logs/${names[$i]}.end"
    case $code in
      0)  printf 'right   %-8s %3s s   %s\n' "${names[$i]}" "$time" "$(grep -E ' right, |are the same, | problems|^chrome: ' "$logs/${names[$i]}.log" | tail -1)" ;;
      77) printf 'left out %-7s         %s\n' "${names[$i]}" "$(tail -1 "$logs/${names[$i]}.log")" ;;
      *)  printf 'WRONG   %-8s %3s s   target/check/%s.log\n' "${names[$i]}" "$time" "${names[$i]}"; tail -25 "$logs/${names[$i]}.log" | sed 's/^/        /'; failed=1 ;;
    esac
  done
  names=("${still[@]}") pids=("${still_pids[@]}")
}
# What does not need anything of the others runs side by side. Then what needs the program and the page.
start words words; start core core; start list list; start build build; finish list
start command command_; start same same; start page page; finish list
start browser browser; finish
[ $failed = 0 ] && echo "Everything that ran was right." || echo "Something is wrong."
exit $failed
