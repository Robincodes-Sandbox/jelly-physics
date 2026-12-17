"""Run one bounded native Metal job at a time from the worktree root."""
import subprocess, sys

jobs = dict(left=360, again=360, right=360, down=90, up=90, shift=90, profile=32, base=90, ledger=360)
jobs.update({f"{q}-{hz}":20 for q in ("low","high","ultra") for hz in (30,60,144)})
if __name__ == '__main__':
    subprocess.run(["cargo","build","--offline","--release","-p","jp-harness","--example","sandbox_lab"],check=True)
    for mode in sys.argv[1:] or jobs:
        subprocess.run(["target/release/examples/sandbox_lab",mode,str(jobs[mode]),"target/sandbox-lab"],check=True)
