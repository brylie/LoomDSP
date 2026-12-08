#!/usr/bin/env python3
"""Time one CI run: the whole run, each job, and each job's long steps.

    python3 ci_times.py [RUN_ID]

Without RUN_ID it reads the latest finished run of ci.yml on main. It needs
`gh`, signed in. It prints:

- the run's wall time, from its creation to the end of its last job (the
  number the project's 10-minute target is about);
- every job, slowest first, with its minutes, its start offset (minutes
  from the run's creation to the job's start: queue wait plus the jobs it
  `needs`), and each step of 8 seconds or more;
- the runner minutes of all jobs together (what the run costs);
- the setup each job pays (checkout, mise, apt, cache restore and save), in
  total, since a job merged into another stops paying it.
"""

import json
import re
import subprocess
import sys
from datetime import datetime

SETUP = ("checkout", "mise-action", "apt-get", "ci-apt-install", "actions/cache", "rust-cache", "Set up job", "Complete job")


def gh_json(*args):
    """Runs `gh` and parses its JSON output."""
    return json.loads(subprocess.run(["gh", *args], capture_output=True, text=True, check=True).stdout)


def clean(text):
    """A job or step name without control characters, which could change
    the terminal (names come from the workflow file of any branch)."""
    return re.sub(r"[\x00-\x1f\x7f]", "", text)


def when(text):
    """A GitHub timestamp as a datetime."""
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def seconds(item):
    """The seconds an item with startedAt and completedAt took, or None."""
    if not item.get("startedAt") or not item.get("completedAt") or item["completedAt"].startswith("0001"):
        return None
    return (when(item["completedAt"]) - when(item["startedAt"])).total_seconds()


def main():
    """Prints the run's times."""
    if len(sys.argv) > 1:
        run_id = sys.argv[1]
    else:
        runs = gh_json("run", "list", "--workflow", "ci.yml", "--branch", "main", "--status", "completed",
                       "--limit", "1", "--json", "databaseId")
        run_id = str(runs[0]["databaseId"])
    run = gh_json("run", "view", run_id, "--json", "createdAt,url,headSha,event,conclusion,jobs")
    jobs = [job for job in run["jobs"] if seconds(job) is not None]
    if not jobs:
        sys.exit(f"run {run_id} has no finished jobs")
    last = max(when(job["completedAt"]) for job in jobs)
    wall = (last - when(run["createdAt"])).total_seconds()
    print(f"Run {run_id} ({run['event']}, {run['conclusion']}, {run['headSha'][:8]}): {run['url']}")
    print(f"Wall time, created to last job: {wall / 60:.1f} min")
    print(f"Runner minutes, all jobs: {sum(seconds(job) for job in jobs) / 60:.1f}")
    setup = 0.0
    print("\nmin  start  job | steps of 8 s or more (start: minutes from the run's creation)")
    for job in sorted(jobs, key=lambda job: -seconds(job)):
        offset = (when(job["startedAt"]) - when(run["createdAt"])).total_seconds()
        steps = []
        for step in job.get("steps", []):
            took = seconds(step)
            if took is None:
                continue
            if any(word in step["name"] for word in SETUP):
                setup += took
            if took >= 8:
                steps.append(f"{clean(step['name'])[:40]} {took:.0f}s")
        print(f"{seconds(job) / 60:4.1f} {offset / 60:5.1f}  {clean(job['name'])} | {', '.join(steps)}")
    print(f"\nSetup steps (checkout, mise, apt, caches, runner set-up), all jobs: {setup / 60:.1f} min")


if __name__ == "__main__":
    main()
