"""Read-only PTY A/B test. Real mode requires stable AC and original preferences isolated."""
import os,pty,fcntl,termios,struct,select,subprocess,tempfile,time,statistics,sys
from pathlib import Path

def sample(binary,seconds,resident=False):
    with tempfile.TemporaryDirectory(prefix="rogtui-mem-bench-") as home:
        m,s=pty.openpty()
        fcntl.ioctl(s,termios.TIOCSWINSZ,struct.pack("HHHH",30,104,0,0))
        env=dict(os.environ,HOME=home,TERM="xterm-256color",XDG_STATE_HOME=home+"/state",XDG_CONFIG_HOME=home+"/config")
        env.pop("ROGTUI_NVML_RESIDENT",None)
        if resident: env["ROGTUI_NVML_RESIDENT"]="1"
        p=subprocess.Popen([str(Path(binary).resolve()),"--no-color"],stdin=s,stdout=s,stderr=s,env=env)
        os.close(s)
        def drain(sec):
            end=time.monotonic()+sec;data=bytearray()
            while time.monotonic()<end and p.poll() is None:
                if select.select([m],[],[],min(.025,max(0,end-time.monotonic())))[0]:
                    try:data.extend(os.read(m,65536))
                    except OSError:break
            return data
        def stats():
            data=Path(f"/proc/{p.pid}/smaps_rollup").read_text().splitlines()
            d={x.split(":")[0]:int(x.split(":")[1].split()[0]) for x in data if x.startswith(("Rss:","Pss:","Private_Clean:","Private_Dirty:","Swap:"))}
            return d["Rss"],d["Pss"],d["Private_Clean"]+d["Private_Dirty"]
        def cpu():
            fields=Path(f"/proc/{p.pid}/stat").read_text().rsplit(")",1)[1].split()
            return (int(fields[11])+int(fields[12])+int(fields[13])+int(fields[14]))/os.sysconf("SC_CLK_TCK")
        try:
            assert b"Profile" in drain(1.3)
            for tab,key,duration in [("Dashboard",b"1",seconds),("RGB",b"4",4),("System",b"5",4)]:
                os.write(m,key);drain(.6)
                start=time.monotonic();c=cpu();samples=[]
                while time.monotonic()-start<duration:
                    drain(.12)
                    samples.append(stats())
                elapsed=time.monotonic()-start
                cpu_pct=(cpu()-c)*100/elapsed
                pss=[x[1]/1024 for x in samples]
                rss=[x[0]/1024 for x in samples]
                uss=[x[2]/1024 for x in samples]
                print(f"{tab}: n={len(samples)} PSS min/med/max={min(pss):.2f}/{statistics.median(pss):.2f}/{max(pss):.2f} MiB RSS median={statistics.median(rss):.2f} USS median={statistics.median(uss):.2f} CPU={cpu_pct:.3f}% one core",flush=True)
            os.write(m,b"q");drain(.3);assert p.wait(timeout=3)==0
        finally:
            if p.poll() is None:p.terminate();p.wait(timeout=3)
            os.close(m)
if len(sys.argv)<2: raise SystemExit("usage: ram_bench.py BINARY [DASHBOARD_SECONDS] [--resident]")
print(sys.argv[1], "resident" if "--resident" in sys.argv else "scoped",flush=True)
sample(sys.argv[1],float(sys.argv[2]) if len(sys.argv)>2 else 15,"--resident" in sys.argv)
