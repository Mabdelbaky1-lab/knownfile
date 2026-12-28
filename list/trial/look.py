# Numbers about the finished list, and old well-known entries of which 20 are to be known by heart
import sys,glob,collections,re
root=sys.argv[1]; L=[]
for f in sorted(glob.glob(root+"/p/*.txt")):
    p=f[-7:-4]; L+=[[p+x.split("\t")[0]]+x.rstrip("\n").split("\t")[1:] for x in open(f,encoding="utf-8").readlines()[1:]]
live={(x[4],x[5],x[6]) for x in L if not x[1]}
same=[x for x in L if x[1]=="old" and x[2]>="2023" and (x[4],x[5],x[6]) in live]
print("old, but the same version is still there today:",len(same),collections.Counter(x[4] for x in same).most_common(8)); print("\n".join("\t".join(x) for x in same[::max(1,len(same)//25)]))
ids={(x[4],x[5]) for x in L if not x[1]}; g=[x for x in L if x[1]=="old" and (x[4],x[5]) not in ids]; print("old, and the program is not in the list at all any more:",len(g),collections.Counter(x[4] for x in g).most_common(8))
r=[x for x in L if x[1]=="replaced"]; print("replaced",len(r),collections.Counter(x[3][:4] for x in r).most_common()); print("in the last 30 days",sum(x[3]>="2026-11-28" for x in r)); print("\n".join("\t".join(x) for x in r[::len(r)//40]))
for s in ("winget","cask","scoop"):
    for st in ("","old","replaced"):
        q=[x for x in L if x[4].startswith(s) and x[1]==st]; print(s,st or "there",len(q),"no file name",sum(not x[11] for x in q),"no host",sum(not x[8] for x in q),"no maker",sum(not x[10] for x in q))
c=collections.Counter(x[0] for x in L); print("two or more programs:",sum(v>1 for v in c.values()),"four:",sum(v>3 for v in c.values()))
W=re.compile(r"^(7zip\.7zip|VideoLAN\.VLC|Notepad\+\+\.Notepad\+\+|Git\.Git|Python\.Python\.3\.9|Rufus\.Rufus|WinSCP\.WinSCP|KeePassXCTeam\.KeePassXC|Mozilla\.Firefox|OBSProject\.OBSStudio|vlc|firefox|iterm2|rectangle|handbrake|7zip|git|nodejs|python|ffmpeg|obsidian)$",re.I)
o=open(sys.argv[2],"w",encoding="utf-8")
for x in L:
    if W.match(x[5]) and x[2]<"2024" and x[1]!="replaced" and x[11]: o.write("\t".join(x)+"\n")
for x in L:
    if re.search(r"nightly|LATEST",x[6]): o.write("ODD\t"+"\t".join(x)+"\n")
