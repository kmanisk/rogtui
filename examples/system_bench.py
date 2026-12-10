"""Compare isolated mock System tab render CPU, including reaped child CPU."""
import os,pty,fcntl,termios,struct,select,subprocess,tempfile,time,statistics,sys
from pathlib import Path
def sample(binary):
    with tempfile.TemporaryDirectory(prefix="rogtui-system-") as home:
        m,s=pty.openpty()
        fcntl.ioctl(s,termios.TIOCSWINSZ,struct.pack("HHHH",30,104,0,0))
        env=dict(os.environ,HOME=home,TERM="xterm-256color",XDG_STATE_HOME=home+"/state",XDG_CONFIG_HOME=home+"/config")
        p=subprocess.Popen([str(Path(binary).resolve()),"--mock","--no-color"],stdin=s,stdout=s,stderr=s,env=env)
        os.close(s)
        def drain(seconds):
            end=time.monotonic()+seconds
            data=bytearray()
            while time.monotonic()<end and p.poll() is None:
                if select.select([m],[],[],min(.02,max(0,end-time.monotonic())))[0]:
                    try:data.extend(os.read(m,65536))
                    except OSError:break
            return data
        def cpu():
            v=Path(f"/proc/{p.pid}/stat").read_text().rsplit(")",1)[1].split()
            # Include reaped child CPU: old System render spawns swaymsg.
            return sum(int(v[i]) for i in (11,12,13,14))/os.sysconf("SC_CLK_TCK")
        try:
            assert b"Profile" in drain(.7)
            os.write(m,b"5"); data=drain(.5)
            assert b"About" in data, bytes(data[-500:])
            # 100 explicit tab selections, spread across 5 seconds to avoid event batching.
            before=cpu();start=time.monotonic()
            for _ in range(100):
                os.write(m,b"5")
                drain(.05)
                assert p.poll() is None
            elapsed=time.monotonic()-start
            used=cpu()-before
            os.write(m,b"q");drain(.3)
            assert p.wait(timeout=3)==0
            return round(used*1000,2), round(elapsed,3)
        finally:
            if p.poll() is None:p.kill();p.wait()
            os.close(m)
if len(sys.argv) != 3:
    raise SystemExit("usage: python examples/system_bench.py BEFORE_BINARY AFTER_BINARY")
for binary in sys.argv[1:]:
    samples=[sample(binary) for _ in range(3)]
    print(binary, "cpu_ms / elapsed_s",samples,"median_cpu_ms",statistics.median(s[0] for s in samples),flush=True)
