#!/usr/bin/env python3
"""Local static preflight; never executes a workflow's commands.

Requires PyYAML, Bash (Git Bash on Windows), and PowerShell when checking a
PowerShell block. Action SHAs additionally need upstream resolution validation.
"""
import argparse
from pathlib import Path
import re
import shutil
import subprocess

import yaml


ROOT = Path(__file__).resolve().parents[2]
EXPRESSION = re.compile(r"\$\{\{.*?\}\}")
ACTION = re.compile(r"[^@\s]+@[0-9a-f]{40}$")


def parse_inline(script, shell, bash, pwsh):
    source = EXPRESSION.sub("WORKFLOW_VALUE", script)
    if shell == "bash":
        if not bash:
            raise SystemExit("Bash not found; pass --bash path to Git Bash or Bash.")
        cmd = [bash, "-n"]
    elif shell == "pwsh":
        if not pwsh:
            raise SystemExit("PowerShell not found; pass --pwsh path.")
        cmd = [pwsh, "-NoProfile", "-NonInteractive", "-Command",
               "$s=[Console]::In.ReadToEnd();$e=$null;$t=$null;"
               "[System.Management.Automation.Language.Parser]::ParseInput($s,[ref]$t,[ref]$e)|Out-Null;"
               "if($e.Count){$e|ForEach-Object {$_.Message};exit 1}"]
    else:
        raise SystemExit(f"Unsupported explicit workflow shell: {shell}")
    # Parser only; do not execute downloaded or inline script content.
    subprocess.run(cmd, input=source.encode("utf-8"), check=True)


def load(path):
    return yaml.load(path.read_text(encoding="utf-8"), Loader=yaml.BaseLoader)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--bash", default=shutil.which("bash"))
    p.add_argument("--pwsh", default=shutil.which("pwsh") or shutil.which("powershell"))
    a = p.parse_args()
    files = sorted((ROOT / ".github/workflows").glob("*.yml"))
    workflows = {f.stem: load(f) for f in files}
    actions = set()
    checked = {"bash": 0, "pwsh": 0}
    for f in files:
        data = workflows[f.stem]
        assert "on" in data and "jobs" in data, f
        for name, job in data["jobs"].items():
            for step in job.get("steps", []):
                if "uses" in step:
                    action = step["uses"]
                    if not action.startswith("./") and not ACTION.fullmatch(action):
                        raise SystemExit(f"Unpinned action in {f.name}/{name}: {action}")
                    actions.add(action)
                if "run" in step and "shell" in step:
                    parse_inline(step["run"], step["shell"], a.bash, a.pwsh)
                    checked[step["shell"]] += 1
    release = workflows["release"]
    assert release["on"]["push"]["tags"] == ["v*"] and "workflow_dispatch" in release["on"]
    assert release["on"]["workflow_dispatch"]["inputs"]["prepare_release"]["default"] == "false"
    assert release["jobs"]["publish"]["if"] == "(github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')) || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && inputs.prepare_release)"
    assert release["jobs"]["publish"]["needs"] == "build"
    assert release["permissions"]["contents"] == "read"
    assert release["jobs"]["publish"]["permissions"]["contents"] == "write"
    assert release["jobs"]["publish"]["steps"][-1]["with"]["draft"] == "true"
    assert any(step.get("run") == "cargo test --locked --workspace --no-fail-fast" for step in release["jobs"]["build"]["steps"])
    targets = release["jobs"]["build"]["strategy"]["matrix"]["include"]
    assert {t["target"] for t in targets} == {
        "x86_64-pc-windows-msvc", "x86_64-unknown-linux-musl", "aarch64-apple-darwin", "x86_64-apple-darwin",
    }
    assert len(targets) == 4
    assert workflows["ci"]["on"]["push"]["branches"] == ["main"]
    assert "workflow_dispatch" in workflows["security"]["on"]
    dependabot = load(ROOT / ".github/dependabot.yml")
    assert len(dependabot["updates"]) == 2
    print(f"Parsed {len(files)} workflow YAML files; explicit shell syntax checks {checked}.")
    print("Verified four native targets, tag or explicit-main draft creation, default manual rehearsal and SHA-pinned actions:")
    for action in sorted(actions):
        print(action)
    print("Static checks only; verify upstream pinned identities and actual target execution separately.")


if __name__ == "__main__":
    main()
