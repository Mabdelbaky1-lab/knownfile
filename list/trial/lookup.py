# Which of the trial's files does the finished list know? Writes one line for each.
import sys,collections
root,out=sys.argv[1],open(sys.argv[2],"w",encoding="utf-8"); n=collections.Counter()
for l in open("want.tsv"):
    k,i,h=l.rstrip("\n").split("\t"); L=[x.rstrip("\n").split("\t") for x in open(f"{root}/p/{h[:3]}.txt",encoding="utf-8")][1:]
    f=[x for x in L if x[0]==h[3:32]]; s=("own" if f[0][4]=="own" else f[0][1] or "known") if f else "miss"; n[k,s]+=1
    out.write("\t".join([k,i,h[:16],s,str(len(f))]+(f[0] if f else []))+"\n")
for x in sorted(n.items()): print(x)
