"""Isolated PTY idle benchmark. Default mock mode; --real opens the live backend (keep AC state stable; automatic power policy can run).
Usage: python examples/idle_bench.py BINARY [SECONDS] [--real] [--once]
"""
import os, pty, fcntl, termios, struct, select, subprocess, tempfile, time, sys, statistics
from pathlib import Path
binary=str(Path(sys.argv[1]).resolve())
seconds=float(sys.argv[2]) if len(sys.argv)>2 else 8
def sample():
 with tempfile.TemporaryDirectory(prefix="rogtui-idle-") as home:
    m,s=pty.openpty()
    fcntl.ioctl(s,termios.TIOCSWINSZ,struct.pack("HHHH",30,104,0,0))
    env=dict(os.environ,HOME=home,TERM="xterm-256color",XDG_CONFIG_HOME=home+"/config",XDG_STATE_HOME=home+"/state")
    t=time.monotonic()
    p=subprocess.Popen([binary,"--no-color"] + ([] if "--real" in sys.argv else ["--mock"]),stdin=s,stdout=s,stderr=s,env=env)
    os.close(s)
    def drain(n):
        end=time.monotonic()+n
        out=b""
        while time.monotonic()<end and p.poll() is None:
            if select.select([m],[],[],min(.05,max(0,end-time.monotonic())))[0]:
                try: out+=os.read(m,65536)
                except OSError: break
        return out
    def stats():
        data=Path(f"/proc/{p.pid}/status").read_text().splitlines()
        cs=sum(int(x.split()[-1]) for x in data if x.startswith(("voluntary_ctxt_switches:","nonvoluntary_ctxt_switches:")))
        st=Path(f"/proc/{p.pid}/stat").read_text().rsplit(")",1)[1].split()
        cpu=(int(st[11])+int(st[12]))/os.sysconf("SC_CLK_TCK")
        return cs,cpu
    try:
        out=b""
        while b"Profile" not in out and time.monotonic()-t<5:
            if select.select([m],[],[],.05)[0]: out+=os.read(m,65536)
        assert b"Profile" in out
        startup=(time.monotonic()-t)*1000
        os.write(m,b"4");drain(.5)
        a,b=stats();start=time.monotonic();drain(seconds);elapsed=time.monotonic()-start;c,d=stats()
        pss=next(int(x.split()[1]) for x in Path(f"/proc/{p.pid}/smaps_rollup").read_text().splitlines() if x.startswith("Pss:"))
        os.write(m,b"q");drain(.5);assert p.wait(timeout=3)==0
        return round(startup,2),round((c-a)/elapsed,2),round((d-b)*100/elapsed,3),pss
    finally:
        if p.poll() is None: p.kill();p.wait()
        os.close(m)
results=[sample() for _ in range(1 if "--once" in sys.argv else 3)]
print("startup_ms,context_switches_per_s,one_core_cpu_pct,pss_kib",results)
print("medians",list(map(statistics.median,zip(*results))))
