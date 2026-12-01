#!/usr/bin/env python3
"""Validate the AXION SDD: backlog, feature docs, traceability, and local links."""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPECS = ROOT / ".specs"
BACKLOG = SPECS / "backlog.json"
REQUIRED = ["spec.md", "plan.md", "tasks.md", "data-model.md", "contracts/README.md", "quickstart.md", "checklist.md"]
GATE_STATUS = {"in_progress", "draft", "approved", "not_started", "blocked"}
TASK_STATUS = {"pending-g4", "pending-cr", "pending", "in_progress", "blocked", "done"}


def link_errors() -> list[str]:
    errors = []
    files = list(SPECS.rglob("*.md")) + [ROOT / "AGENTS.md", ROOT / "README.md"]
    for file in files:
        if not file.exists():
            continue
        body = re.sub(r"(?ms)^```.*?^```[^\n]*", "", file.read_text(encoding="utf-8"))
        for link in re.findall(r"\]\(([^()\s]+)\)", body):
            target = link.split("#", 1)[0]
            if not target or "://" in target or target.startswith("mailto:"):
                continue
            if not (file.parent / target).exists():
                errors.append(f"{file.relative_to(ROOT)}: missing link {target}")
    return errors


def test_plan_errors(features):
    path = SPECS / "quality" / "test-plan.json"
    if not path.exists():
        return ["missing quality/test-plan.json"]
    plan = json.loads(path.read_text(encoding="utf-8"))
    tests = plan.get("tests", [])
    acs = {a["id"] for f in features for a in f["acceptance_criteria"]}
    errors = []
    seen = set()
    for t in tests:
        for key in ("id", "ac", "tier", "planned_path", "fixture", "command", "status"):
            if not t.get(key):
                errors.append(f"{t.get('id', '?')}: test plan missing {key}")
        if t.get("id") in seen:
            errors.append(f"{t.get('id')}: duplicate test id")
        seen.add(t.get("id"))
        if t.get("ac") not in acs:
            errors.append(f"{t.get('id')}: unknown AC {t.get('ac')}")
    covered = {t.get("ac") for t in tests}
    for ac in sorted(acs - covered):
        errors.append(f"{ac}: no planned test in test-plan.json")
    return errors


def playbook_errors():
    directory = SPECS / "plan" / "providers"
    if not directory.exists():
        return ["missing plan/providers"]
    files = [p for p in sorted(directory.glob("*.md")) if p.name != "README.md"]
    errors = []
    if len(files) < 9:
        errors.append("expected at least 9 provider playbooks")
    for p in files:
        text = p.read_text(encoding="utf-8")
        if "## 2. L0-L5 matrix" not in text:
            errors.append(f"{p.name}: missing L0-L5 matrix section")
        if re.search(r"^\| L6 \|", text, re.M) or re.search(r"^\| L7 \|", text, re.M):
            errors.append(f"{p.name}: contains removed L6/L7 row")
        for section in ("## 1.", "## 2.", "## 3.", "## 4.", "## 5."):
            if section not in text:
                errors.append(f"{p.name}: missing section {section}")
    return errors


def evidence_errors():
    path = SPECS / "quality" / "evidence-ledger.jsonl"
    if not path.exists():
        return ["missing quality/evidence-ledger.jsonl"]
    required = ("task_id", "commit", "command", "exit_code", "tests_passed", "tests_failed", "evidence", "timestamp")
    errors = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            errors.append(f"evidence-ledger.jsonl:{number}: invalid JSON")
            continue
        if "_schema" in obj:
            continue
        for key in required:
            if key not in obj:
                errors.append(f"evidence-ledger.jsonl:{number}: missing {key}")
    return errors


def banned_word_errors(features):
    pattern = re.compile(r"\b(fast|easy|robust|intuitive|smooth|quick)\b", re.I)
    errors = []
    for f in features:
        for a in f["acceptance_criteria"]:
            if pattern.search(a["text"]):
                errors.append(f"{a['id']}: unmeasured word in acceptance criterion: {a['text']}")
    return errors


def main() -> int:
    errors: list[str] = []
    warnings: list[str] = []
    backlog = json.loads(BACKLOG.read_text(encoding="utf-8"))
    features = backlog["features"]
    gates = {g["id"]: g for g in backlog["gates"]}
    milestones = {m["id"] for m in backlog["milestones"]}
    ids = [f["id"] for f in features]

    expected_ids = [f"{i:03d}" for i in range(1, len(features) + 1)]
    if ids != expected_ids:
        errors.append("feature ids must be contiguous from 001 in order")
    if len(ids) != len(set(ids)):
        errors.append("duplicate feature id")
    for g in gates.values():
        if g["status"] not in GATE_STATUS:
            errors.append(f"gate {g['id']}: invalid status {g['status']}")

    all_req: dict[str, str] = {}
    all_ac: dict[str, str] = {}
    all_task: dict[str, str] = {}
    for f in features:
        fid = f["id"]
        if f["milestone"] not in milestones:
            errors.append(f"{fid}: unknown milestone {f['milestone']}")
        for dep in f["depends_on"]:
            if dep not in ids:
                errors.append(f"{fid}: unknown dependency {dep}")
        folder = SPECS / "features" / f"{fid}-{f['slug']}"
        for name in REQUIRED:
            if not (folder / name).exists():
                errors.append(f"{fid}: missing {name}")
        spec_path = folder / "spec.md"
        if not spec_path.exists():
            continue
        spec = spec_path.read_text(encoding="utf-8")
        if "## 8. Path when blocked" not in spec:
            errors.append(f"{fid}: spec missing Path when blocked section")
        reqs = {r["id"]: r for r in f["requirements"]}
        acs = {a["id"]: a for a in f["acceptance_criteria"]}
        for rid, r in reqs.items():
            if rid in all_req:
                errors.append(f"duplicate requirement {rid}")
            all_req[rid] = fid
            if not r["acceptance"]:
                errors.append(f"{rid}: no acceptance criterion")
            for aid in r["acceptance"]:
                if aid not in acs:
                    errors.append(f"{rid}: unknown AC {aid}")
            if rid not in spec:
                errors.append(f"{fid}: spec does not contain {rid}")
        for aid, a in acs.items():
            if aid in all_ac:
                errors.append(f"duplicate AC {aid}")
            all_ac[aid] = fid
            if aid not in spec:
                errors.append(f"{fid}: spec does not contain {aid}")
            if not a["reqs"]:
                errors.append(f"{aid}: maps to no requirement")
            for rid in a["reqs"]:
                if rid not in reqs:
                    errors.append(f"{aid}: unknown requirement {rid}")
        nfr_ids = [n["id"] for n in f["nfrs"]]
        if len(nfr_ids) != len(set(nfr_ids)):
            errors.append(f"{fid}: duplicate NFR id")
        tasks = {t["id"]: t for t in f["tasks"]}
        for tid, t in tasks.items():
            if tid in all_task:
                errors.append(f"duplicate task {tid}")
            all_task[tid] = fid
            if t["status"] not in TASK_STATUS:
                errors.append(f"{tid}: invalid status {t['status']}")
            if not t["verify_cmd"].strip():
                errors.append(f"{tid}: empty verify_cmd")
            if not t["traces"]:
                errors.append(f"{tid}: no traceability")
            for ref in t["traces"]:
                if ref not in all_req and ref not in all_ac:
                    errors.append(f"{tid}: unknown trace {ref}")
            for dep in t["blocked_by"]:
                if dep not in tasks:
                    errors.append(f"{tid}: unknown task dependency {dep}")

    # dependency cycles
    graph = {f["id"]: f["depends_on"] for f in features}
    state: dict[str, int] = {}

    def dfs(node: str, stack: list[str]) -> None:
        if state.get(node) == 1:
            errors.append("dependency cycle: " + " -> ".join(stack + [node]))
            return
        if state.get(node) == 2:
            return
        state[node] = 1
        for dep in graph.get(node, []):
            dfs(dep, stack + [node])
        state[node] = 2

    for fid in graph:
        dfs(fid, [])

    errors += link_errors()
    errors += test_plan_errors(features)
    errors += playbook_errors()
    errors += evidence_errors()
    errors += banned_word_errors(features)

    # legacy docs/research links are known-broken (A-011); report as warning only
    for file in (ROOT / "docs" / "research").glob("*.md"):
        body = file.read_text(encoding="utf-8")
        for link in re.findall(r"\]\(([^()\s]+)\)", body):
            target = link.split("#", 1)[0]
            if target and "://" not in target and not (file.parent / target).exists():
                warnings.append(f"legacy {file.relative_to(ROOT)}: broken link {target}")

    for w in warnings:
        print(f"WARN {w}")
    for e in errors:
        print(f"ERROR {e}", file=sys.stderr)
    if errors:
        print(f"FAILED: {len(errors)} error(s)", file=sys.stderr)
        return 1
    print(
        f"OK: {len(features)} features, {len(all_req)} requirements, {len(all_ac)} acceptance criteria, "
        f"{len(all_task)} tasks, {len(gates)} gates, {len(milestones)} milestones."
    )
    if warnings:
        print(f"{len(warnings)} legacy warning(s) recorded (A-011).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
