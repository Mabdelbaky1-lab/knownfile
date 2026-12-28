# Trial 2: does the fingerprint without the signature part stay the same, when a loader is made anew for each visitor?
# Runs on GitHub's Windows computers. Every file is hashed and deleted, never started.
import hashlib,json,os,re,struct,subprocess,sys,tempfile,time,uuid
D=tempfile.mkdtemp(); os.makedirs("out",exist_ok=True); T=os.path.join(D,"f.exe")
UA="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36"
OID=bytes.fromhex("3031300d060960864801650304020105000420")
def look(b):
    r={"size":len(b),"sha256":hashlib.sha256(b).hexdigest()}
    if b[:2]!=b"MZ": r["problem"]="no program: "+repr(b[:60]); return r
    pe=struct.unpack_from("<I",b,60)[0]; opt=pe+24; magic=struct.unpack_from("<H",b,opt)[0]
    sec=opt+(96 if magic==0x10b else 112)+32; off,n=struct.unpack_from("<II",b,sec); cs=opt+64
    end=off if n else len(b); h=hashlib.sha256(b[:cs]+b[cs+4:sec]+b[sec+8:end]+b[off+n:] if n else b[:cs]+b[cs+4:sec]+b[sec+8:])
    r.update(authenticode=h.hexdigest(),signature_at=off,signature_bytes=n,after_signature=len(b)-off-n if n else 0,checksum=b[cs:cs+4].hex(),head=hashlib.sha256(b[:end]).hexdigest())
    c=b[off:off+n]; i=c.find(OID); r["written_in_signature"]=c[i+len(OID):i+len(OID)+32].hex() if i>=0 else None
    r["agrees"]=r["written_in_signature"]==r["authenticode"]
    return r
PS="$s=Get-AuthenticodeSignature -LiteralPath $env:FF; \"$($s.Status)|$($s.SignerCertificate.GetNameInfo('SimpleName',$false))\""
def sign(p): return subprocess.run(["pwsh","-NoProfile","-Command",PS],capture_output=True,text=True,env=dict(os.environ,FF=p)).stdout.strip()
def fetch(u):
    if os.path.exists(T): os.remove(T)
    q=subprocess.run(["curl","-sSL","-m","300","--max-filesize","400000000","-A",UA,"-w","%{http_code} %{url_effective}","-o",T,u],capture_output=True,text=True)
    if not os.path.exists(T): return {"problem":q.stdout[:200]+q.stderr[:200]}
    r=look(open(T,"rb").read()); r["signed"]=sign(T); r["from"]=q.stdout[:160]; os.remove(T); return r
G=lambda extra="":"https://dl.google.com/tag/s/appguid%3D%7B8A69D345-D564-463C-AFF1-A69D9E530F96%7D%26iid%3D%7B"+str(uuid.uuid4()).upper()+"%7D%26lang%3D"+(extra or "en")+"%26browser%3D5%26usagestats%3D1%26appname%3DGoogle%2520Chrome%26needsadmin%3Dprefers%26ap%3D-arch_x64-statsdef_1%26installdataindex%3Dempty/update2/installers/ChromeSetup.exe"
C=[("chrome",lambda i:G()),("chrome arabic",lambda i:G("ar")),("dropbox",lambda i:"https://www.dropbox.com/download?plat=win"),("opera",lambda i:"https://net.geo.opera.com/opera/stable/windows"),
   ("opera with campaign",lambda i:"https://net.geo.opera.com/opera/stable/windows?utm_source=google&utm_medium=pa&utm_campaign=test%d"%i),("firefox plain",lambda i:"https://download.mozilla.org/?product=firefox-stub&os=win&lang=en-US"),("firefox arabic",lambda i:"https://download.mozilla.org/?product=firefox-stub&os=win&lang=ar"),
   ("firefox full",lambda i:"https://download.mozilla.org/?product=firefox-latest-ssl&os=win64&lang=en-US"),("brave",lambda i:"https://laptop-updates.brave.com/latest/winx64"),("edge",lambda i:"https://go.microsoft.com/fwlink/?linkid=2108834&Channel=Stable&language=en"),("edge arabic",lambda i:"https://go.microsoft.com/fwlink/?linkid=2108834&Channel=Stable&language=ar")]
R=[]
def add(name,way,r): r.update(name=name,way=way,at=time.strftime("%H:%M:%SZ",time.gmtime())); R.append(r); print(json.dumps(r),flush=True); json.dump(R,open("out/auth-%s.json"%sys.argv[1],"w"),indent=1)
if sys.argv[1]=="plain":
    for name,u in C:
        for i in range(3):
            try: add(name,"address",fetch(u(i)))
            except Exception as e: add(name,"address",{"problem":repr(e)[:300]})
            time.sleep(3)
else: # as a person does it: a real window, the button on the maker's page
    from selenium import webdriver
    from selenium.webdriver.common.by import By
    w=sys.argv[1]
    def start():
        d=tempfile.mkdtemp()
        if w=="firefox":
            o=webdriver.FirefoxOptions(); o.set_preference("browser.download.folderList",2); o.set_preference("browser.download.dir",d); o.set_preference("browser.download.useDownloadDir",True); return webdriver.Firefox(options=o),d
        o=webdriver.EdgeOptions() if w=="edge" else webdriver.ChromeOptions(); o.add_experimental_option("prefs",{"download.default_directory":d,"download.prompt_for_download":False,"safebrowsing.enabled":True})
        return (webdriver.Edge if w=="edge" else webdriver.Chrome)(options=o),d
    P=[("firefox","https://www.firefox.com/en-US/",r"download\.mozilla\.org|/thanks"),("firefox via a search","https://www.firefox.com/en-US/?utm_source=google&utm_medium=cpc&utm_campaign=x",r"download\.mozilla\.org|/thanks"),
       ("opera","https://www.opera.com/download",r"net\.geo\.opera\.com/opera/stable/windows|opera\.com/computer/thanks"),("dropbox","https://www.dropbox.com/install",r"download\?.*plat=win|/downloading|dropbox\.com/download"),("chrome","https://www.google.com/chrome/",None)]
    for turn in range(2):
        for name,page,rx in P:
            b=None
            try:
                b,d=start(); b.set_page_load_timeout(60); b.get(page); time.sleep(5); hit=None
                if rx:
                    for a in b.find_elements(By.TAG_NAME,"a"):
                        if re.search(rx,a.get_attribute("href") or ""): hit=a; break
                    if hit is None and not [n for n in os.listdir(d)]: raise Exception("no link at "+b.current_url)
                else:
                    for s in ["#js-download-hero","button[id*=download]","a[id*=download]"]:
                        e=b.find_elements(By.CSS_SELECTOR,s)
                        if e: hit=e[0]; break
                    if hit is None: raise Exception("no button at "+b.current_url)
                if hit is not None:
                    try: hit.click()
                    except Exception: b.execute_script("arguments[0].click()",hit)
                end=time.time()+90; f=None
                while time.time()<end and not f:
                    n=os.listdir(d); g=[x for x in n if not re.search(r"(?i)\.(crdownload|part|tmp)$",x) and os.path.getsize(os.path.join(d,x))>50000]
                    if g and len(g)==len(n): f=g[0]
                    else: time.sleep(2)
                if not f: raise Exception("nothing arrived at "+b.current_url+" "+str(os.listdir(d)))
                p=os.path.join(d,f); time.sleep(1); r=look(open(p,"rb").read()); r["signed"]=sign(p); r["file"]=f; os.remove(p); add(name,"window",r)
            except Exception as e: add(name,"window",{"problem":repr(e)[:400]})
            finally:
                try: b.quit()
                except Exception: pass
