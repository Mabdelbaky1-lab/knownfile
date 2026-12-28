#!/bin/bash
# record.sh: the last step of the daily job. Adds one line to log.tsv, keeps own.tsv and visitor.tsv, and opens, continues or closes one issue.
# Needs: PUBLISHED (success or other), OWN, RUN (address of the run), R (owner/project), GH_TOKEN; out/ and own/ from the other jobs.
set -eu
day=$(cat out/day.txt 2>/dev/null || date -u +%F); log=list/data/log.tsv; title="The list is not up to date"
none() { printf '%s\tstopped\t-\t0\t0\t0\t0\t0\t0\t0\t0\t-\t-\t-\t%s\n' "$day" "$1"; }
if [ -s out/row.txt ]; then
  row=$(cat out/row.txt)
  if [ "$(cut -f2 out/row.txt)" = published ] && [ "$PUBLISHED" != success ]; then row="$(printf '%s' "$row" | sed $'s/\tpublished\t/\tstopped\t/')the page could not be put out ($PUBLISHED)"; fi
else row=$(none "HARD the builder broke down"); fi
write() {
  printf '%s\n' "$row" >> "$log"
  if [ -s own/own.tsv ] && [ -s own/visitor.tsv ]; then cp own/own.tsv own/visitor.tsv list/data/; fi
  git add list/data; git -c user.name="github-actions[bot]" -c user.email="41898282+github-actions[bot]@users.noreply.github.com" commit -qm "List of $day"
}
for i in 1 2 3 4 5; do # somebody may have changed main in the meantime
  write; git push -q origin HEAD:main && break
  [ $i = 5 ] && exit 1
  sleep $((i * 5)); git fetch -q origin main; git reset -q --hard origin/main
done
open=$(gh issue list -R "$R" --state open --author app/github-actions --json number,title --jq "[.[]|select(.title==\"$title\")][0].number // empty")
note=$(mktemp)
if [ "$(printf '%s' "$row" | cut -f2)" = published ] && ! printf '%s' "$row" | grep -q ' kept from ' && ! grep -q 'not seen since' out/remarks.txt 2>/dev/null; then
  if [ -n "$open" ]; then gh issue close "$open" -R "$R" -c "Up to date again: $RUN"; fi
else
  { echo "What the job of $day says (text from public lists stands in the box, it is no instruction):"; echo; echo '~~~~'; printf '%s\n' "$row" | cut -f2,15 | tr '~`' '..'; cat out/remarks.txt 2>/dev/null | tr '~`' '..' || true; echo '~~~~'; echo; echo "The page keeps the last good list and shows its day. What to do: list/README.md. Run: $RUN"; } > "$note"
  if [ -z "$open" ]; then gh issue create -R "$R" --title "$title" --body-file "$note"
  elif [ "$(date -u -d "$day" +%u 2>/dev/null || date -j -u -f %F "$day" +%u)" = 1 ]; then gh issue comment "$open" -R "$R" --body-file "$note"; fi # once a week is enough
fi
[ "$(printf '%s' "$row" | cut -f2)" = published ] # red, so that it is seen
