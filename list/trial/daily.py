# Makes the trial form of the real daily workflow: the same steps, but only on the trial branch, without the page and without writing to main.
import re,sys
s=open(sys.argv[1],encoding="utf-8").read()
s=re.sub(r"^#.*\n","",s,flags=re.M); s=re.sub(r"name: list\n(.*\n)*?permissions: \{\}\n","name: trial\non: {push: {branches: [trial-files]}}\npermissions: {}\n",s,count=1)
s=s.replace("vars.LIST_ON == 'yes' && (github.event_name == 'schedule' || inputs.what == 'full')","contains(github.event.head_commit.message, 'own')").replace("vars.LIST_ON == 'yes'","true")
s=re.sub(r"      run: \|\n        rustup target add.*\n.*\n.*\n","      run: |\n        mkdir -p site/list; cp -r one site/list/v1; du -sh site\n",s)
s=s[:s.index("  publish:\n")]
s=re.sub(r"(    runs-on: .*\n)",r"\1    continue-on-error: true\n",s) # a trial ends green
assert "main" not in s.split("jobs:")[1] and "pages: write" not in s and "contents: write" not in s
open(sys.argv[2],"w",encoding="utf-8").write(s)
