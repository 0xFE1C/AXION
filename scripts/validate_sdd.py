"""Validate the executable task graph and local SDD references using the standard library."""

from collections import Counter
import json
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[1]
SPEC = ROOT / ".agent" / "specs"
GRAPH = SPEC / "05-task-graph.json"
PRD = SPEC / "01-prd.md"
DOMAIN_WORKFLOWS = SPEC / "03-contracts" / "domain-workflows.md"
STATUSES = {"PENDING", "IN_PROGRESS", "VERIFYING", "DONE", "BLOCKED"}
MILESTONES = tuple(f"G{index}" for index in range(7))


def dependencies(task_id, by_id, closures, stack=()):
    if task_id in stack:
        raise ValueError("Dependency cycle: " + " -> ".join((*stack, task_id)))
    if task_id in closures:
        return closures[task_id]

    found = set()
    for dependency_id in by_id[task_id]["depends_on"]:
        if dependency_id not in by_id:
            raise ValueError(f"{task_id} references missing dependency {dependency_id}")
        found.add(dependency_id)
        found.update(dependencies(dependency_id, by_id, closures, (*stack, task_id)))
    closures[task_id] = found
    return found


def validate_graph(graph):
    tasks = graph["tasks"]
    by_id = {task["id"]: task for task in tasks}
    errors = []
    if len(tasks) != len(by_id):
        errors.append("Duplicate task IDs")
    prd_ids = set(re.findall(r"\bREQ-[A-Z0-9-]+\b", PRD.read_text(encoding="utf-8")))
    phase_names = set(graph["phases"])
    priorities = Counter()
    progress = [
        json.loads(line)
        for line in (ROOT / ".agent/state/progress.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    for task in tasks:
        task_id = task["id"]
        if task["status"] not in STATUSES:
            errors.append(f"{task_id}: invalid status")
        if task["phase"] not in phase_names:
            errors.append(f"{task_id}: unknown phase")
        if not task["acceptance_criteria"] or not task["verify_cmd"].strip():
            errors.append(f"{task_id}: missing acceptance or verification")
        for path in task["contract_refs"]:
            if not (ROOT / path).exists():
                errors.append(f"{task_id}: missing contract reference {path}")
        for requirement in set(task["prd_refs"]) - prd_ids:
            errors.append(f"{task_id}: unknown requirement {requirement}")
        if task.get("historical"):
            if task.get("requires_user_path") or task.get("completion_scope") not in {"component", "skeleton"}:
                errors.append(f"{task_id}: historical task claims product evidence")
            continue
        gate = task.get("gate")
        priority = task.get("priority")
        if gate not in MILESTONES or not isinstance(priority, int) or priority < 1:
            errors.append(f"{task_id}: missing or invalid release gate/priority")
        priorities[(gate, priority)] += 1
        expected_release_gate = "profile" if gate == "G6" else "core"
        if task.get("release_gate") != expected_release_gate:
            errors.append(f"{task_id}: incorrect release type")
        if expected_release_gate == "profile" and not task.get("profile"):
            errors.append(f"{task_id}: optional task missing capability profile")
        if task.get("requires_user_path") != (task.get("completion_scope") == "product"):
            errors.append(f"{task_id}: user-path evidence does not match completion scope")
        for dependency_id in task["depends_on"]:
            dependency_gate = by_id.get(dependency_id, {}).get("gate")
            if dependency_gate and gate and dependency_gate > gate:
                errors.append(f"{task_id}: depends on later-gate task {dependency_id}")
        for group in task.get("activation_dependencies_any", []):
            if not group or any(by_id.get(item, {}).get("release_gate") != "profile" for item in group):
                errors.append(f"{task_id}: invalid alternative profile activation prerequisite")
        if task["status"] == "DONE":
            evidence = next(
                (
                    item for item in reversed(progress)
                    if item.get("task_id") == task_id
                    and item.get("status", item.get("to")) == "DONE"
                ),
                {},
            )
            if evidence.get("exit_code") != 0 or not evidence.get("evidence"):
                errors.append(f"{task_id}: DONE without successful progress evidence")
            if task.get("requires_user_path") and evidence.get("tests_passed", 0) < 1:
                errors.append(f"{task_id}: DONE without a positive passing test count")

    for (gate, priority), count in priorities.items():
        if count > 1:
            errors.append(f"{gate}: duplicate priority {priority}")
    closures = {}
    for task_id in by_id:
        try:
            dependencies(task_id, by_id, closures)
        except ValueError as error:
            errors.append(str(error))
            break

    core_release = graph["release_core_task"]
    ancestors = closures.get(core_release, set())
    core_expected = {
        task["id"] for task in tasks if task.get("release_gate") == "core"
    }
    if core_release not in core_expected:
        errors.append(f"{core_release}: invalid core release task")
    for task_id in core_expected - ancestors - {core_release}:
        errors.append(f"{task_id}: core release does not depend on this core task")
    for task_id in ancestors:
        if by_id[task_id].get("release_gate") == "profile":
            errors.append(f"{task_id}: optional profile blocks the core release")

    ready = sorted(
        (
            task for task in tasks
            if not task.get("historical")
            and task["status"] == "PENDING"
            and all(by_id.get(dep, {}).get("status") == "DONE" for dep in task["depends_on"])
        ),
        key=lambda task: (task.get("gate", ""), task.get("priority", 0), task["id"]),
    )
    expected_next = ready[0]["id"] if ready else None
    if graph.get("next_task") != expected_next:
        errors.append(f"next_task should be {expected_next}")

    cases = re.findall(r"Kasus(?: penerimaan)? `(workflow_\w+)` \(`(T\d+)`\)", DOMAIN_WORKFLOWS.read_text(encoding="utf-8"))
    if len(cases) < 7 or len(cases) != len({test for test, _ in cases}):
        errors.append("Missing or duplicate workflow test cases in the domain contract")
    for test, task_id in cases:
        if f" -- {test} --exact" not in by_id.get(task_id, {}).get("verify_cmd", ""):
            errors.append(f"{task_id}: verification does not run {test} exactly")
    return errors


def validate_local_links():
    markdown = [ROOT / "SDD.md", ROOT / ".agent" / "AGENTS.md"]
    markdown += list(SPEC.glob("*.md"))
    markdown += list((SPEC / "03-contracts").glob("*.md"))
    markdown += list((ROOT / "docs" / "research").glob("*.md"))
    errors = []
    for file in markdown:
        body = re.sub(r"(?ms)^\x60\x60\x60.*?^\x60\x60\x60[^\n]*", "", file.read_text(encoding="utf-8"))
        for link in re.findall(r"\]\(([^()\s]+)\)", body):
            target = link.split("#", 1)[0]
            if target and "://" not in target and not (file.parent / target).exists():
                errors.append(f"{file.relative_to(ROOT)}: missing relative link {target}")
    return errors


def main():
    graph = json.loads(GRAPH.read_text(encoding="utf-8"))
    errors = validate_graph(graph) + validate_local_links()
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    print(f"Validated {len(graph['tasks'])} tasks, dependency gates, local links, and workflow tests.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
