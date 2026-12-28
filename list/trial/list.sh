# The whole job on GitHub's computer, with two real days one after the other, and the numbers that we want to see.
set -x
mkdir -p out; T=$(date -u +%F); Y=$(date -u -d yesterday +%F); B=$PWD/target/release/trial-list
cargo build --release --offline 2>&1 | tail -3
nproc; free -m | head -2; df -m . | tail -1
bash copy.sh "$PWD/copies"
S=""; for n in winget cask scoop-Main scoop-Extras scoop-Versions scoop-Nonportable scoop-Games scoop-Java; do S="$S --$n $PWD/copies/$n"; done
D="--own data/own.tsv --reports data/reports.tsv --visitor data/visitor.tsv"
run() { /usr/bin/time -v $B build --day $1 $S --archive copies/winget.tgz $D --out $2 --facts out/facts-$2.txt --proposals out/proposals-$2.tsv --remark remark-$2.txt $3 2> build-$2.log; echo "exit $?"; grep -vE '^\s+(Average|Swaps|File system|Socket|Signals|Page size|Exit|Major|Minor|Invol|Volun)' build-$2.log; }
run $T one
run $T two
$B head > log.tsv
$B check --out one --twin two --log log.tsv --fixed data/fixed.tsv --reports data/reports.tsv --remark remark-one.txt --row row.txt; echo "check: $?"
cat row.txt >> log.tsv; cat out/facts-one.txt
python3 lookup.py one out/lookup.tsv
# sizes
for k in p n; do rm -rf z; cp -r one/$k z; ls -l z | awk 'NR>1{s+=$5;n++;if($5>m)m=$5}END{print "'$k' raw: all",s,"middle",s/n,"most",m}'; gzip -9 -r z; ls -l z | awk 'NR>1{s+=$5;n++;if($5>m)m=$5}END{print "'$k' packed: all",s,"middle",s/n,"most",m}'; done
mkdir -p out/one/p out/one/n; cp one/now.json one/visitor.tsv out/one/; cp log.tsv out/
for p in 9b6 533 107 842 221 0ff 000 fff; do cp one/p/$p.txt out/one/p/; done; for p in 4af 000 fff; do cp one/n/$p.txt out/one/n/; done
tar czf full.tgz one log.tsv
# candidates for the 20 old fingerprints that we want to know by heart
cat one/p/*.txt | grep -v '^#' | awk -F'\t' '$3<"2024-01-01"' | shuf -n 3000 --random-source=<(yes) > out/old-lines.tsv
wc -c out/* | tail -1
