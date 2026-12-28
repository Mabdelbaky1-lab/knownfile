#!/bin/bash
# copy.sh FOLDER [TIME]: copies the public lists with their histories into FOLDER, side by side.
# A list that does not come leaves no folder: then the builder keeps the last good part of it.
# With TIME (for tests, like "2026-12-27T12:00:00Z") the copies are set back to that moment.
set -u
to=$1; back=${2:-}; mkdir -p "$to"; cd "$to" || exit 2
export GIT_TERMINAL_PROMPT=0
get() { # name, address, more options
  local n=$1 u=$2 try; shift 2
  for try in 1 2 3; do
    rm -rf "$n"
    timeout 1500 git clone -q --bare --single-branch "$@" "$u" "$n" && break
    rm -rf "$n"; sleep $((try * 20))
  done
  [ -d "$n" ] || { echo "$n: no copy"; return 1; }
  if [ -n "$back" ]; then
    git -C "$n" update-ref HEAD "$(git -C "$n" rev-list -1 --first-parent --before="$back" HEAD)"
  fi
  echo "$n: $(git -C "$n" log -1 --format='%H %cI') $(du -sm "$n" | cut -f1) MB after $SECONDS s"
}
winget() {
  get winget https://github.com/microsoft/winget-pkgs --filter=blob:none || return
  # today's state of exactly the change that the copy ends with
  curl -sSfL --retry 5 --retry-delay 20 -m 1200 -o winget.tgz "https://codeload.github.com/microsoft/winget-pkgs/tar.gz/$(git -C winget rev-parse HEAD)" || rm -rf winget winget.tgz
  echo "winget archive after $SECONDS s"
}
winget &
get cask https://github.com/Homebrew/homebrew-cask &
for b in Main Extras Versions Nonportable Java; do get scoop-$b https://github.com/ScoopInstaller/$b & done
get scoop-Games https://github.com/Calinou/scoop-games &
wait
ls -d winget cask scoop-*; exit 0
