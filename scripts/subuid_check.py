#!/usr/bin/env python3
"""A runtime that is not root gives each plugin a uid of its own (faz-10/04).

As root: makes a user with a /etc/subuid and /etc/subgid range (removed at
the end if this script made it), starts `edgeslotd run` as that user with
three plugins and checks: a and b run as different ids of the range; each
can open its output again by name (/dev/stdout); a's work folder (and its
`work_dirs`) survives a restart; Landlock still keeps a out of /tmp; b's
work folder cannot be read with a's uid (checked by uid, Landlock aside);
c's `[[mount]]` of a work folder is writable; b sees a private /dev
(faz-11/03: /dev/null there, /dev/ptmx not); the runtime's user can still
delete the state folder after the run.

Usage: sudo python3 scripts/subuid_check.py [--out results/<file>.json] [--bin-dir target/release]
This machine's arch; board: not measured.
"""
import argparse
import json
import os
import pwd
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
USER = "edgeslot-sub"

A = r"""echo uid=$(id -u); echo gid=$(id -g)
echo reopen > /dev/stdout && echo reopen=ok
echo $(id -u) >> data/db/runs
echo runs=$(wc -l < data/db/runs)
if (echo x > /tmp/es-escape-$$) 2>/dev/null; then echo escape=yes; rm -f /tmp/es-escape-$$; else echo escape=no; fi
[ "$(wc -l < data/db/runs)" -ge 2 ] && exec sleep 600
exit 1"""
B = r"""echo uid=$(id -u); echo gid=$(id -g)
echo reopen > /dev/stdout && echo reopen=ok
umask 077; echo s > secret
if [ -e /dev/ptmx ]; then echo dev=visible; else echo dev=hidden; fi
[ -c /dev/null ] && echo null=ok
exec sleep 600"""
C = r"""echo uid=$(id -u); echo gid=$(id -g)
echo ok > /var/log/es-sub/x && echo mount-write=ok
exec sleep 600"""


def manifest(name, script, extra=""):
    return (f'name = "{name}"\nversion = "1"\nexec = "/bin/sh"\nargs = ["-c", {json.dumps(script)}]\n'
            f"{extra}")


def ensure_user():
    made = False
    try:
        pwd.getpwnam(USER)
    except KeyError:
        subprocess.run(["useradd", "-M", "-s", "/usr/sbin/nologin", USER], check=True)
        made = True
    if not any(l.startswith(USER + ":") for l in open("/etc/subuid")):
        subprocess.run(["usermod", "--add-subuids", "600000-665535",
                        "--add-subgids", "600000-665535", USER], check=True)
    return pwd.getpwnam(USER), made


def log_of(state, name):
    try:
        return open(os.path.join(state, name, "plugin.log")).read()
    except OSError:
        return ""


def last_state(err, name):
    """The last state the runtime printed for `name` (plain folders have no run.json)."""
    last = {"state": None, "restarts": None}
    for l in err.splitlines():
        m = re.match(rf"edgeslotd: {name} (\w+).*\(restarts (\d+)\)", l)
        if m:
            last = {"state": m.group(1).lower(), "restarts": int(m.group(2))}
    return last


def field(text, key):
    vals = [l.split("=", 1)[1] for l in text.splitlines() if l.startswith(key + "=")]
    return vals[-1] if vals else None


def as_uid_can_read(uid, path):
    pid = os.fork()
    if pid == 0:
        try:
            os.setgroups([])
            os.setgid(uid)
            os.setuid(uid)
            open(path).read()
            os._exit(0)
        except OSError:
            os._exit(1)
    return os.waitpid(pid, 0)[1] == 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--label", help="the machine, e.g. a cloud VM (default: this container)")
    ap.add_argument("--apparmor", action="store_true",
                    help="load packaging/apparmor/edgeslotd for the copied binary (faz-12/03)")
    a = ap.parse_args()
    if os.geteuid() != 0:
        raise SystemExit("run as root (it makes a user and starts the runtime as that user)")
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd"], cwd=ROOT, check=True)
    es_src = os.path.join(os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release")), "edgeslotd")
    user, made = ensure_user()
    sub = next(l.strip().split(":") for l in open("/etc/subuid") if l.startswith(USER + ":"))
    lo, n = int(sub[1]), int(sub[2])
    w = tempfile.mkdtemp(prefix="es-subuid-")
    os.chmod(w, 0o755)
    d = None
    res = {}
    try:
        es = os.path.join(w, "edgeslotd")
        shutil.copy(es_src, es)
        if a.apparmor:
            subprocess.run(["sh", os.path.join(ROOT, "scripts", "apparmor_load.sh"), es], check=True)
        plugins, state = os.path.join(w, "plugins"), os.path.join(w, "state")
        for name, script, extra in [
            ("a", A, 'work_dirs = ["data/db"]\n'),
            ("b", B, ""),
            ("c", C, '[[mount]]\ntarget = "/var/log/es-sub"\nwork = "log"\n'),
        ]:
            os.makedirs(os.path.join(plugins, name))
            open(os.path.join(plugins, name, "slot.toml"), "w").write(manifest(name, script, extra))
        subprocess.run(["chown", "-R", f"{user.pw_uid}:{user.pw_gid}", w], check=True)
        run_as = dict(user=user.pw_uid, group=user.pw_gid, extra_groups=[])
        feats = json.loads(subprocess.run([es, "features"], capture_output=True, text=True,
                                          **run_as).stdout)
        errf = open(os.path.join(w, "runtime.err"), "w")
        d = subprocess.Popen([es, "run", plugins, "--state-dir", state], cwd=w,
                             stdout=subprocess.DEVNULL, stderr=errf, **run_as)
        t0 = time.monotonic()
        while time.monotonic() - t0 < 15:
            if (field(log_of(state, "a"), "runs") == "2" and "reopen=ok" in log_of(state, "b")
                    and "mount-write" in log_of(state, "c")):
                break
            time.sleep(0.3)
        time.sleep(0.5)
        logs = {p: log_of(state, p) for p in "abc"}
        ids = {p: field(logs[p], "uid") for p in "abc"}
        st = {p: os.stat(os.path.join(state, p, "work")) for p in "ab"}
        ua = int(ids["a"]) if ids["a"] else -1
        peek = as_uid_can_read(ua, os.path.join(state, "b", "work", "secret")) if ua > 0 else None
        d.terminate()
        d.wait(timeout=20)
        d = None
        errf.close()
        err = open(os.path.join(w, "runtime.err")).read()
        runs = {p: last_state(err, p) for p in "abc"}
        cleanup = subprocess.run(["rm", "-rf", state], **run_as, capture_output=True, text=True)
        res = {
            "step": "faz-10/04-kok-olmayan-kullanici",
            "machine": f"{os.uname().machine} {a.label or 'container'} ({os.uname().release}); board: ölçülmedi",
            "runtime_user": f"{USER} uid {user.pw_uid}, subuid {lo}+{n}",
            "features_subuid": feats.get("subuid"),
            "landlock_abi": feats.get("landlock_abi"),
            "uids": ids,
            "gids": {p: field(logs[p], "gid") for p in "abc"},
            "work_owner": {p: f"{st[p].st_uid}:{st[p].st_gid} {oct(st[p].st_mode & 0o7777)}" for p in "ab"},
            "reopen_stdout": {p: "reopen=ok" in logs[p] for p in "ab"},
            "a_runs_after_restart": field(logs["a"], "runs"),
            "a_escape_tmp": field(logs["a"], "escape"),
            "a_uid_reads_b_secret": peek,
            "c_mount_write": "mount-write=ok" in logs["c"],
            "b_dev": field(logs["b"], "dev"),
            "b_dev_null": field(logs["b"], "null"),
            "runs": runs,
            "runtime_cleans_state": cleanup.returncode == 0,
            "runtime_warnings": [l for l in err.splitlines() if "warning" in l or "subuid" in l][:5],
        }
        in_range = all(i and lo <= int(i) < lo + n for i in ids.values())
        res["passed"] = bool(
            in_range and len(set(ids.values())) == 3 and all(res["reopen_stdout"].values())
            and res["a_runs_after_restart"] == "2" and res["a_escape_tmp"] == "no"
            and peek is False and res["c_mount_write"]
            and res["b_dev"] == "hidden" and res["b_dev_null"] == "ok" and res["runtime_cleans_state"]
            and runs["b"]["state"] == "running" and runs["c"]["state"] == "running")
        if not res["passed"]:
            res["logs"] = {p: logs[p][-600:] for p in "abc"}
            res["runtime_err"] = err[-1500:]
    finally:
        if a.apparmor:
            subprocess.run(["sh", os.path.join(ROOT, "scripts", "apparmor_load.sh"), "--remove"])
        if d:
            d.terminate()
            d.wait(timeout=20)
        shutil.rmtree(w, ignore_errors=True)
        if made:
            subprocess.run(["userdel", USER], capture_output=True)
            for f in ("/etc/subuid", "/etc/subgid"):
                lines = [l for l in open(f) if not l.startswith(USER + ":")]
                open(f, "w").writelines(lines)
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res.get("passed") else 1


if __name__ == "__main__":
    sys.exit(main())
