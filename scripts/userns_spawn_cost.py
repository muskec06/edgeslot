#!/usr/bin/env python3
"""Cost of a private /dev for a runtime that is not root (faz-11/03).

Run as an unprivileged user (e.g. `su -s /bin/sh nobody -c "python3 -I
scripts/userns_spawn_cost.py"`): 300 fork+exec of /bin/true, plain and with
what each plugin child of a non-root runtime now does first (a user
namespace mapping its own user, a mount namespace, a tmpfs over /dev).
Prints medians and p90 in microseconds. This machine; board: not measured.
"""
import ctypes, os, time, json
libc = ctypes.CDLL(None, use_errno=True)
u, g = os.getuid(), os.getgid()
def child(ns):
    if ns:
        os.unshare(os.CLONE_NEWUSER | os.CLONE_NEWNS)
        open("/proc/self/setgroups","w").write("deny")
        open("/proc/self/uid_map","w").write(f"{u} {u} 1")
        open("/proc/self/gid_map","w").write(f"{g} {g} 1")
        if libc.mount(b"none", b"/", None, 0x4000 | 0x40000, None): os._exit(3)   # MS_REC|MS_PRIVATE
        if libc.mount(b"tmpfs", b"/dev", b"tmpfs", 2 | 8, b"mode=755,size=64k"): os._exit(4)
    os.execv("/bin/true", ["true"])
def run(ns, n=300):
    t=[]
    for _ in range(n):
        t0=time.perf_counter(); pid=os.fork()
        if pid==0:
            try: child(ns)
            finally: os._exit(9)
        _,st=os.waitpid(pid,0); t.append(time.perf_counter()-t0)
        assert os.waitstatus_to_exitcode(st)==0, st
    t.sort(); return {"median_us": round(t[len(t)//2]*1e6), "p90_us": round(t[int(len(t)*.9)]*1e6)}
print(json.dumps({"plain": run(False), "userns_dev": run(True)}))
