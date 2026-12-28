# The whole job on GitHub's computer, with two real days one after the other, and the numbers that we want to see.
set -x
mkdir -p out; T=$(date -u +%F); Y=$(date -u -d yesterday +%F); B=$PWD/target/release/trial-list
cargo build --release --offline 2>&1 | tail -3
nproc; free -m | head -2; df -m . | tail -1
bash copy.sh "$PWD/copies"
S=""; for n in winget cask scoop-Main scoop-Extras scoop-Versions scoop-Nonportable scoop-Games scoop-Java; do S="$S --$n $PWD/copies/$n"; done
D="--own data/own.tsv --reports data/reports.tsv --visitor data/visitor.tsv"
run() { /usr/bin/time -v $B build --day $1 $S --archive $A $D --out $2 --facts out/facts-$2.txt --proposals out/proposals-$2.tsv --remark remark-$2.txt $3 2> build-$2.log; echo "exit $?"; grep -vE '^\s+(Average|Swaps|File system|Socket|Signals|Page size|Exit|Major|Minor|Invol|Volun)' build-$2.log; }
# yesterday, then today: two real days one after the other
bash copy.sh "$PWD/before" "${Y}T03:17:00Z"
S0=$S; S=${S//copies/before}; A=before/winget.tgz; D0=$D; sed "s/$T/$Y/g" data/own.tsv > own0.tsv; D=${D/data\/own.tsv/own0.tsv}; run $Y zero; S=$S0; D=$D0; A=copies/winget.tgz
$B head > log.tsv
$B check --out zero --log log.tsv --fixed data/fixed.tsv --reports data/reports.tsv --row row.txt; echo "check: $?"; cat row.txt >> log.tsv
run $T one
run $T two
$B check --out one --twin two --log log.tsv --fixed data/fixed.tsv --reports data/reports.tsv --remark remark-one.txt --row row.txt; echo "check: $?"
cat row.txt >> log.tsv; cat out/facts-one.txt; ls -la out
python3 lookup.py one out/lookup.tsv
# sizes
for k in p n; do rm -rf z; cp -r one/$k z; ls -l z | awk 'NR>1{s+=$5;n++;if($5>m)m=$5}END{print "'$k' raw: all",s,"middle",s/n,"most",m}'; gzip -9 -r z; ls -l z | awk 'NR>1{s+=$5;n++;if($5>m)m=$5}END{print "'$k' packed: all",s,"middle",s/n,"most",m}'; done
mkdir -p out/one/p out/one/n; cp one/now.json one/visitor.tsv out/one/; cp log.tsv out/
for p in 9b6 533 107 842 221 0ff 000 fff; do cp one/p/$p.txt out/one/p/; done; for p in 4af 000 fff; do cp one/n/$p.txt out/one/n/; done
tar czf full.tgz one log.tsv
python3 look.py one out/old-lines.tsv
# winget does not answer today: its part of yesterday stays, the others are of today
sed '$d' log.tsv > log0.tsv; tail -2 log0.tsv | cut -c1-200
S=${S/copies\/winget /copies/none }; run $T kept "--last zero --log log0.tsv"; $B check --out kept --log log0.tsv --fixed data/fixed.tsv --reports data/reports.tsv --remark remark-kept.txt; echo "check: $?"
# a report at once
time $B patch --last one --log log.tsv --reports data/reports.tsv --visitor data/visitor.tsv --out quick; $B check --out quick --log log.tsv --fixed data/fixed.tsv --reports data/reports.tsv; echo "check: $?"
wc -c out/* | tail -1
