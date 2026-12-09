"""Offline match of Cargo.lock against a RustSec advisory-db checkout.

Usage: python3 -I scripts/audit_deps.py Cargo.lock <advisory-db dir>
(git clone --depth 1 https://github.com/rustsec/advisory-db). Stands in
for `cargo audit`, which is not installed: data only, nothing is run from
the database. Prints one line per advisory that applies, then a summary;
exits 1 if any vulnerability (not informational) applies.
"""
import os
import re
import sys
import tomllib


def ver(s):
    s = s.split("+")[0]
    core, _, pre = s.partition("-")
    parts = [int(x) for x in core.split(".")]
    while len(parts) < 3:
        parts.append(0)
    # A pre-release sorts before its release.
    return (parts[0], parts[1], parts[2], 0 if pre else 1, pre)


def one(req, v):
    req = req.strip()
    m = re.match(r"^(>=|<=|>|<|=|\^|~)?\s*([0-9][0-9A-Za-z.\-+]*)$", req)
    if not m:
        raise ValueError(req)
    op, r = m.group(1) or "^", m.group(2)
    rv = ver(r)
    n = len(r.split("-")[0].split("."))
    if op == ">=":
        return v >= rv
    if op == ">":
        return v > rv
    if op == "<=":
        return v <= rv
    if op == "<":
        return v < rv
    if op == "=":
        return v[:n] == rv[:n] if n < 3 else v[:4] == rv[:4]
    if op == "~":
        hi = (rv[0], rv[1] + 1, 0, 0, "") if n >= 2 else (rv[0] + 1, 0, 0, 0, "")
        return rv <= v < hi
    # caret
    if rv[0] > 0 or n == 1:
        hi = (rv[0] + 1, 0, 0, 0, "")
    elif rv[1] > 0 or n == 2:
        hi = (0, rv[1] + 1, 0, 0, "")
    else:
        hi = (0, 0, rv[2] + 1, 0, "")
    return rv <= v < hi


def matches(reqs, v):
    return any(all(one(p, v) for p in r.split(",")) for r in reqs)


def main():
    lock = tomllib.load(open(sys.argv[1], "rb"))
    pkgs = {}
    for p in lock["package"]:
        if "source" in p:  # registry crates only
            pkgs.setdefault(p["name"], []).append(p["version"])
    root = os.path.join(sys.argv[2], "crates")
    hits, checked, vulns = 0, 0, 0
    for name, versions in sorted(pkgs.items()):
        d = os.path.join(root, name)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            text = open(os.path.join(d, f), encoding="utf-8").read()
            m = re.search(r"```toml\n(.*?)```", text, re.S)
            if not m:
                continue
            a = tomllib.loads(m.group(1))
            adv = a["advisory"]
            if adv.get("withdrawn"):
                continue
            checked += 1
            vs = a.get("versions", {})
            for v in versions:
                vv = ver(v)
                if matches(vs.get("patched", []), vv) or matches(vs.get("unaffected", []), vv):
                    continue
                hits += 1
                kind = adv.get("informational", "vulnerability")
                vulns += kind == "vulnerability"
                print(f"{adv['id']} {name} {v} [{kind}] {adv.get('title', '')}")
    print(f"summary: {len(pkgs)} registry crates, {checked} advisories checked, {hits} apply")
    return 1 if vulns else 0


sys.exit(main())
