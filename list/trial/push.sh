#!/bin/bash
# push.sh "Run list own auth": sends a neutral copy of the builder to the branch trial-files (never to main, no history of main) and prints the run's number
set -eu
L=$(cd "$(dirname "$0")/.." && pwd); R=$L/../lab/trial; G=~/.local/bin/gh; export GH_PROMPT_DISABLED=1
mkdir -p "$R"; cd "$R"
[ -d .git ] || { git init -q -b trial-files; git remote add origin https://github.com/Mabdelbaky1-lab/portfolio.git; git config user.name "Mohamed Abdelbaky"; git config user.email 247258503+Mabdelbaky1-lab@users.noreply.github.com; }
[ "$(git branch --show-current)" = trial-files ]
find . -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
mkdir -p src .github/workflows; cp "$L"/src/*.rs src/; mkdir -p core; cp -r "$L/../core/src" "$L/../core/Cargo.toml" core/; sed 's#"../core"#"core"#' "$L/Cargo.toml" > Cargo.toml; cp "$L/copy.sh" "$L"/trial/{auth.py,lookup.py,look.py,list.sh,want.tsv} .; cp -r "$L/data" data; cp "$L/trial/trial.yml" .github/workflows/
case "$1" in *daily*) # the real daily workflow, with the folders as they are in the project
  rm -rf ./* ; mkdir -p list; cp -r "$L"/{src,data,Cargo.toml,Cargo.lock,copy.sh} list/; cp -r "$L/../core" core; rm -rf core/target core/dist core/tests core/examples
  [ -s "$L/../lab/log.tsv" ] && cp "$L/../lab/log.tsv" list/data/log.tsv
  python3 -I "$L/trial/daily.py" "$L/../.github/workflows/list.yml" .github/workflows/trial.yml;;
esac
[ -f "$L/trial/extra.sh" ] && cp "$L/trial/extra.sh" .
LC_ALL=C sed -i '' -e 's/knownfile/trial/g; s/KNOWNFILE/TRIAL/g; s/KnownFile/Trial/g' $(grep -rlI -i knownfile --exclude-dir=.git .)
! grep -rIi knownfile --exclude-dir=.git .
git add -A; git commit -q --allow-empty -m "$1"
git -c credential.helper= -c credential.helper="!$HOME/.local/bin/gh auth git-credential" push -q origin trial-files
S=$(git rev-parse HEAD); for i in 1 2 3 4 5 6 7 8; do sleep 4; N=$($G api "repos/Mabdelbaky1-lab/portfolio/actions/runs?head_sha=$S" --jq '.workflow_runs[0].id // empty'); [ -n "$N" ] && break; done
echo "$N" | tee -a "$L/../lab/runs.txt"
