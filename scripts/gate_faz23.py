#!/usr/bin/env python3
"""Phase 23 gate (faz-23/06): runtime and agent OTA from the fleet,
two-factor sign-in, the server's own metrics and history that outlives a
restart, end to end, x86_64 container (D-049: no board).

  agent_ota   a real agent installed as the `edgeslot` slot updates
              itself from the fleet's repository and rolls back a version
              that cannot reach its server (faz-23/01; cargo test with
              real processes)
  rollout     an agent rollout goes through two real devices, and a bad
              version halts at the canary, which rolls back (faz-23/02)
  runtime     edgeslotd's own self-update and rollback (D-056, the slot
              faz-23/01 extended), its tests
  totp        a user over real HTTP: password alone is refused once
              two-factor is on, password + code signs in, the same code
              again is refused, a recovery code signs in once
              (faz-23/03; codes computed here, RFC 6238)
  metrics     /metrics: 401 without a token, parses; with 10 000 demo
              devices the median of 30 scrapes is < 50 ms; /readyz 200
              (faz-23/04)
  history     a demo server stopped with SIGTERM writes history.bin; a
              server started on the folder without the demo serves the
              same field data; 10 000 devices x 8 keys: file size, write
              and read time (faz-23/05)
  security    panel XSS check (when Playwright is here) and the faz-22
              regression tests
  units       cargo test: edgeslot-fleet, edgeslotd, the agent fleet tests
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz23.py [--out results/<date>-gate-faz23.json] [--keep] [--quick]
x86 numbers only; board: not measured.
"""
import argparse
import base64
import hashlib
import hmac
import json
import os
import platform
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import Api, run, token  # noqa: E402
from gate_faz22 import free_port, stop  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def totp(secret, t=None):
    """RFC 6238: SHA-1, 6 digits, 30 s steps."""
    key = base64.b32decode(secret + "=" * (-len(secret) % 8))
    step = int((time.time() if t is None else t) // 30)
    mac = hmac.new(key, struct.pack(">Q", step), hashlib.sha1).digest()
    o = mac[-1] & 15
    return "%06d" % ((struct.unpack(">I", mac[o:o + 4])[0] & 0x7FFFFFFF) % 1_000_000)


def post(base, path, body, bearer=None):
    h = {"Content-Type": "application/json"}
    if bearer:
        h["Authorization"] = f"Bearer {bearer}"
    req = urllib.request.Request(base + path, data=json.dumps(body).encode(), method="POST", headers=h)
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, json.loads(r.read() or b"null"), r.headers.get("Set-Cookie") or ""
    except urllib.error.HTTPError as e:
        try:
            v = json.loads(e.read() or b"null")
        except ValueError:
            v = None
        return e.code, v, ""


def get(url, bearer=None):
    h = {"Authorization": f"Bearer {bearer}"} if bearer else {}
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=h), timeout=20) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


def start(fleet, data, extra, procs, wait_s=600):
    listen = f"127.0.0.1:{free_port()}"
    p = subprocess.Popen([fleet, "serve", "--quiet", "--listen", listen, "--data", data] + extra,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    procs.append(p)
    line = p.stdout.readline()  # printed once the demo (if any) is set up
    if "listening" not in line:
        raise RuntimeError(f"server did not start: {line!r}")
    return p, "http://" + listen


def cargo_tests(name, cmd):
    t0 = time.monotonic()
    # Tests leave scratch folders under TMPDIR (faz-27/02): a folder of
    # their own, removed after (short name: Unix sockets go there).
    tmp = tempfile.mkdtemp(prefix="es.g", dir="/tmp")
    os.chmod(tmp, 0o1777)
    try:
        p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, env={**os.environ, "TMPDIR": tmp})
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    ran = sum(int(x.split()[0]) for x in p.stdout.split("test result: ok. ")[1:])
    return {"ok": p.returncode == 0 and ran > 0, "tests": ran, "s": round(time.monotonic() - t0, 1),
            **({} if p.returncode == 0 else {"tail": (p.stdout + p.stderr)[-800:]})}


def parse_metrics(text):
    """Every sample line `name{labels} value` after its # TYPE."""
    typed, out = set(), {}
    for line in text.splitlines():
        if line.startswith("# TYPE "):
            typed.add(line.split()[2])
            continue
        if line.startswith("#") or not line:
            continue
        key, value = line.rsplit(" ", 1)
        name = key.split("{")[0]
        base = next((name[:-len(s)] for s in ("_bucket", "_sum", "_count", "_total")
                     if name.endswith(s) and name[:-len(s)] in typed), name)
        if base not in typed:
            raise ValueError(f"{name}: no TYPE")
        out[key] = float(value)
    return out


def check_totp(fleet, w, procs):
    r = {}
    data = os.path.join(w, "totp")
    p = subprocess.run([fleet, "admin", "user", "ana", "--data", data, "--role", "operator"],
                       input="a long gate password\n", capture_output=True, text=True)
    r["user_rc"] = p.returncode
    srv, base = start(fleet, data, ["--require-2fa"], procs)
    pw = "a long gate password"
    s, _, cookie = post(base, "/api/v1/session", {"user": "ana", "password": pw})
    sess = cookie.split(";")[0].split("=", 1)[1] if "=" in cookie else ""
    r["password_login"] = s
    # Gated until it is set up.
    r["gated"] = get(base + "/api/v1/devices", sess)[0]
    s, v, _ = post(base, "/api/v1/users/me/2fa", {"password": pw}, sess)
    secret = (v or {}).get("secret", "")
    r["setup"] = s
    s, v, _ = post(base, "/api/v1/users/me/2fa/confirm", {"code": totp(secret)}, sess)
    codes = (v or {}).get("recovery_codes") or []
    r["confirm"], r["recovery_codes"] = s, len(codes)
    s, v, _ = post(base, "/api/v1/session", {"user": "ana", "password": pw})
    r["password_only"] = [s, (v or {}).get("error", {}).get("code")]
    # The confirm used this step's code: the next step's is new.
    code = totp(secret, time.time() + 30)
    s, _, cookie = post(base, "/api/v1/session", {"user": "ana", "password": pw, "code": code})
    r["with_code"] = s
    sess2 = cookie.split(";")[0].split("=", 1)[1] if "=" in cookie else ""
    r["signed_in_devices"] = get(base + "/api/v1/devices", sess2)[0]
    r["same_code_again"] = post(base, "/api/v1/session", {"user": "ana", "password": pw, "code": code})[0]
    rc = codes[0] if codes else ""
    r["recovery"] = post(base, "/api/v1/session", {"user": "ana", "password": pw, "code": rc})[0]
    r["recovery_again"] = post(base, "/api/v1/session", {"user": "ana", "password": pw, "code": rc})[0]
    stop(srv)
    ok = (r["user_rc"] == 0 and r["password_login"] == 200 and r["gated"] == 403 and r["setup"] == 200
          and r["confirm"] == 200 and r["recovery_codes"] == 10 and r["password_only"] == [403, "totp_required"]
          and r["with_code"] == 200 and r["signed_in_devices"] == 200 and r["same_code_again"] == 401
          and r["recovery"] == 200 and r["recovery_again"] == 401)
    return ok, r


def check_metrics(fleet, w, procs, devices):
    r = {"devices": devices}
    data = os.path.join(w, "metrics")
    tok = token(fleet, data)
    mport = free_port()
    t0 = time.monotonic()
    srv, base = start(fleet, data, ["--demo", str(devices), "--metrics-listen", f"127.0.0.1:{mport}"], procs)
    r["start_s"] = round(time.monotonic() - t0, 1)
    r["no_token"] = get(base + "/metrics")[0]
    s, text = get(base + "/metrics", tok)
    r["with_token"] = s
    time.sleep(5)
    ts = []
    for _ in range(30):
        t = time.perf_counter()
        s, text = get(f"http://127.0.0.1:{mport}/metrics")
        ts.append((time.perf_counter() - t) * 1000)
    m = parse_metrics(text)
    r["median_ms"] = round(statistics.median(ts), 2)
    r["max_ms"] = round(max(ts), 2)
    r["bytes"] = len(text)
    r["devices_metric"] = sum(v for k, v in m.items() if k.startswith("edgeslot_fleet_devices{"))
    r["readyz"] = get(base + "/readyz")[0]
    stop(srv)
    ok = (r["no_token"] == 401 and r["with_token"] == 200 and r["median_ms"] < 50
          and r["devices_metric"] == devices and r["readyz"] == 200)
    return ok, r


def check_history(fleet, w, procs, quick):
    r = {}
    data = os.path.join(w, "history")
    tok = token(fleet, data)
    srv, base = start(fleet, data, ["--demo", "5"], procs)
    a = Api(base, tok)
    dev = a.call("GET", "/api/v1/devices")[1]["devices"][0]["id"]
    d = a.call("GET", f"/api/v1/devices/{dev}")[1]
    plugin, key = d["preview_history"][0]
    path = f"/api/v1/devices/{dev}/preview?plugin={plugin}&key={key}"
    before = a.call("GET", path)[1]["points"]
    srv.send_signal(signal.SIGTERM)
    r["stop_rc"] = srv.wait(timeout=30)
    r["saved"] = "history saved" in srv.stderr.read()
    r["file_bytes"] = os.path.getsize(os.path.join(data, "history.bin"))
    srv, base = start(fleet, data, [], procs)
    after = Api(base, tok).call("GET", path)[1]["points"]
    s, csv = get(base + path + "&format=csv", tok)
    stop(srv)
    r["points_before"], r["points_after"] = len(before), len(after)
    r["same"] = bool(before) and after[:len(before) - 1] == before[:-1]
    r["csv_lines"] = len(csv.splitlines()) if s == 200 else s
    ok = (r["stop_rc"] == 0 and r["saved"] and r["same"] and len(after) >= len(before) - 1
          and r["csv_lines"] == len(after) + 1)
    if not quick:
        p = subprocess.run(["cargo", "run", "-q", "--release", "-p", "edgeslot-fleet", "--example",
                            "history_size", "--", "10000", os.path.join(w, "history-size")],
                           cwd=ROOT, capture_output=True, text=True)
        try:
            r["size_10000x8"] = json.loads(p.stdout.strip().splitlines()[-1])
        except (ValueError, IndexError):
            r["size_10000x8"] = {"rc": p.returncode, "stderr": p.stderr[-400:]}
        sz = r["size_10000x8"]
        ok = ok and sz.get("same_after_reload") is True and sz.get("snapshot_ms", sz.get("write_ms", 1e9)) < 10_000
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--keep", action="store_true", help="keep the work folder (debugging)")
    ap.add_argument("--quick", action="store_true", help="100 demo devices; skip the long cargo checks")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet"], cwd=ROOT)
    fleet = os.path.join(ROOT, "target", "release", "edgeslot-fleet")
    w = tempfile.mkdtemp(prefix="es-gate23-")
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        checks["totp"], out["totp"] = check_totp(fleet, w, procs)
        checks["history"], out["history"] = check_history(fleet, w, procs, a.quick)
        checks["metrics"], out["metrics"] = check_metrics(fleet, w, procs, 100 if a.quick else 10_000)
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
        for p in procs:
            try:
                p.wait(timeout=30)
            except subprocess.TimeoutExpired:
                p.kill()

    if a.quick:
        print(json.dumps({"checks": checks, **out}, indent=2), "\nwork:", w)
        sys.exit(0 if all(checks.values()) else 1)

    fleet_test = ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet", "--"]
    out["agent_ota"] = cargo_tests("agent_ota", fleet_test + [
        "an_agent_updates_itself_and_rolls_back_one_that_cannot_reach_its_server"])
    out["rollout"] = cargo_tests("rollout", fleet_test + [
        "an_agent_rollout_goes_through_and_a_bad_one_halts_at_the_canary"])
    out["runtime"] = cargo_tests("runtime", ["cargo", "test", "-q", "-p", "edgeslotd", "--test",
                                             "runtime_update"])
    for k in ("agent_ota", "rollout", "runtime"):
        checks[k] = out[k]["ok"]

    sec = {}
    if subprocess.run(["node", "-e", 'require("playwright")'], capture_output=True).returncode == 0:
        p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "panel_xss_check.py")],
                           cwd=ROOT, capture_output=True, text=True)
        sec["panel_xss"] = p.returncode == 0
    else:
        sec["panel_xss"] = "skipped: no playwright"
    for name, cmd in (
            ("sandbox", ["cargo", "test", "-q", "-p", "edgeslotd", "--test", "sandbox", "--",
                         "a_subscriber_cannot_reopen_its_ring_writable",
                         "a_plugin_cannot_reach_another_plugins_descriptors"]),
            ("http", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                      "slow_clients", "keep_alive", "oversized", "a_panicking_handler", "parked",
                      "reloads_are_throttled", "webhooks_to_this_machine", "two_factor", "metrics_need"]),
            ("fuzz", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--test", "fuzz"])):
        sec[name] = cargo_tests(name, cmd)
    checks["security"] = (sec["panel_xss"] is not False
                          and all(v["ok"] for v in sec.values() if isinstance(v, dict)))
    out["security"] = sec

    t = {}
    for name, cmd in (("fleet", ["cargo", "test", "-q", "-p", "edgeslot-fleet"]),
                      ("edgeslotd", ["cargo", "test", "-q", "-p", "edgeslotd"]),
                      ("agent", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet"])):
        t[name] = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True).returncode == 0
    checks["units"] = all(t.values())
    out["units"] = t

    musl = os.path.join(ROOT, "target", "x86_64-unknown-linux-musl", "release", "edgeslot-fleet")
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--target", "x86_64-unknown-linux-musl"],
        cwd=ROOT)
    web = os.path.join(ROOT, "crates", "edgeslot-fleet", "web")
    out["size"] = {"edgeslot_fleet_x86_64_musl_bytes": os.path.getsize(musl),
                   "panel_assets_bytes": sum(os.path.getsize(os.path.join(web, f)) for f in os.listdir(web))}

    out["checks"] = checks
    out["pass"] = sum(bool(v) for v in checks.values())
    out["total"] = len(checks)
    text = json.dumps(out, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    if not a.keep:
        shutil.rmtree(w, ignore_errors=True)
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
