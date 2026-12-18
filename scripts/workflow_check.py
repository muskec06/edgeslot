#!/usr/bin/env python3
"""Checks the GitHub Actions workflows without running them (faz-35/03).

For every .github/workflows/*.yml:
- it parses as YAML and has name, on and jobs; each job has runs-on and
  steps, and each step exactly one of `uses` and `run`;
- `uses` names a version (owner/action@ref);
- a script a step runs (bash/sh/python3 scripts/...) exists;
- secrets reach a step only through `env`, never inside `run` text;
- nothing publishes: no write permission to contents, no release action,
  no `gh release`.

Usage: python3 scripts/workflow_check.py [repository root]
Needs PyYAML (python3-yaml); without it the check says so and fails.
"""

import pathlib
import re
import sys

try:
    import yaml
except ImportError:
    print("workflow_check: PyYAML missing (apt-get install python3-yaml)")
    sys.exit(1)

RELEASE_ACTIONS = ("softprops/action-gh-release", "actions/create-release",
                   "ncipollo/release-action", "actions/upload-release-asset")
SCRIPT = re.compile(r"\b(?:bash|sh|python3)\s+(scripts/[\w./-]+)")


def check(root: pathlib.Path, path: pathlib.Path) -> list:
    errs = []
    rel = path.relative_to(root)
    try:
        doc = yaml.safe_load(path.read_text())
    except yaml.YAMLError as e:
        return [f"{rel}: not YAML: {e}"]
    if not isinstance(doc, dict):
        return [f"{rel}: not a mapping"]
    # YAML 1.1 reads the key `on` as true.
    on = doc.get("on", doc.get(True))
    for key, val in (("name", doc.get("name")), ("on", on), ("jobs", doc.get("jobs"))):
        if not val:
            errs.append(f"{rel}: no {key}")
    perms = [doc.get("permissions")]
    for name, job in (doc.get("jobs") or {}).items():
        if not isinstance(job, dict):
            errs.append(f"{rel}: job {name} is not a mapping")
            continue
        perms.append(job.get("permissions"))
        if "runs-on" not in job:
            errs.append(f"{rel}: job {name}: no runs-on")
        steps = job.get("steps")
        if not isinstance(steps, list) or not steps:
            errs.append(f"{rel}: job {name}: no steps")
            continue
        for i, step in enumerate(steps, 1):
            where = f"{rel}: job {name} step {i}"
            if not isinstance(step, dict) or ("uses" in step) == ("run" in step):
                errs.append(f"{where}: needs exactly one of uses and run")
                continue
            uses = step.get("uses")
            if uses is not None:
                if not re.fullmatch(r"[\w.-]+/[\w./-]+@[\w.-]+", str(uses)):
                    errs.append(f"{where}: uses {uses!r} names no version")
                if str(uses).split("@")[0] in RELEASE_ACTIONS:
                    errs.append(f"{where}: {uses} publishes a release")
                continue
            run = str(step["run"])
            if "secrets." in run:
                errs.append(f"{where}: a secret inside run (pass it in env)")
            if re.search(r"\bgh\s+release\b", run):
                errs.append(f"{where}: gh release publishes")
            for s in SCRIPT.findall(run):
                if not (root / s).is_file():
                    errs.append(f"{where}: {s} does not exist")
    for p in perms:
        if p == "write-all" or (isinstance(p, dict) and p.get("contents") == "write"):
            errs.append(f"{rel}: write permission to contents")
    return errs


def main() -> int:
    root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
    files = sorted((root / ".github" / "workflows").glob("*.yml"))
    if not files:
        print("workflow_check: no workflows")
        return 1
    errs = [e for f in files for e in check(root, f)]
    for e in errs:
        print("workflow_check:", e)
    if not errs:
        print(f"workflow_check: {len(files)} workflows ok")
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
