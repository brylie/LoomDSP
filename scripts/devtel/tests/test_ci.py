"""Tests for the CI import (scripts/devtel/ci.py), with made-up GitHub
answers. Nothing here uses the network."""

import json
import os
import shutil
import sys
import unittest
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ci  # noqa: E402
import devtel  # noqa: E402
from test_devtel import StoreTestCase, attributes_of  # noqa: E402

LOG = "\n".join([
    "﻿2026-12-16T10:00:00.0000000Z ##[group]Run lscpu | grep -E 'Model name|^CPU'",
    "2026-12-16T10:00:00.1000000Z Model name:                              Test CPU 9000",
    "2026-12-16T10:01:30.5000000Z \x1b[32m    Finished\x1b[0m `test` profile [unoptimized + debuginfo] target(s) in 1m 20s",
    "2026-12-16T10:01:31.0000000Z     Starting 3 tests across 2 binaries (5 tests skipped)",
    "2026-12-16T10:01:32.0000000Z         PASS [   0.500s] (1/3) kudelma-core quick",
    "2026-12-16T10:01:50.0000000Z         \x1b[32mPASS\x1b[0m [  12.000s] (2/3) kudelma-lab::integration slow::one",
    "2026-12-16T10:01:52.0000000Z         FAIL [  15.000s] (3/3) kudelma-lab bad",
    "2026-12-16T10:01:52.0000000Z      Summary [  21.000s] 3 tests run: 2 passed, 1 failed, 5 skipped",
    "2026-12-16T10:01:52.1000000Z         FAIL [  15.000s] (3/3) kudelma-lab bad",
])


def job(number, name, start, end, conclusion="success", steps=()):
    """A job as GitHub lists it, at minutes past ten."""
    return {
        "id": number, "name": name, "conclusion": conclusion, "labels": ["ubuntu-latest"], "steps": list(steps),
        "created_at": "2026-12-16T10:00:00Z", "started_at": "2026-12-16T10:%02d:00Z" % start,
        "completed_at": "2026-12-16T10:%02d:00Z" % end,
    }


def a_run(number=1, attempt=1, conclusion="success", status="completed"):
    """A run as GitHub lists it."""
    return {
        "id": number, "run_attempt": attempt, "status": status, "conclusion": conclusion, "event": "pull_request",
        "name": "CI", "head_branch": "topic", "head_sha": "abc", "html_url": "https://example.test/1",
        "created_at": "2026-12-16T10:00:00Z", "run_started_at": "2026-12-16T10:00:00Z",
        "updated_at": "2026-12-16T10:20:00Z", "pull_requests": [],
    }


STEP = {"number": 1, "name": "Tests\x1b[31m", "conclusion": "success",
        "started_at": "2026-12-16T10:01:00Z", "completed_at": "2026-12-16T10:09:00Z"}
EMPTY_STEP = dict(STEP, number=2, name="Nothing", completed_at="2026-12-16T10:01:00Z")
JOBS = [
    job(11, "Coverage tests (1/2)", 1, 10, steps=[STEP, EMPTY_STEP]),
    job(12, "Coverage tests (2/2)", 1, 8),
    job(13, "Coverage", 10, 12),
    job(14, "Code metrics", 5, 4, "skipped"),
]


class FakeGitHub:
    """Answers the calls the import makes, and records them."""

    def __init__(self, runs, jobs=JOBS, log=LOG, left=5000):
        self.runs, self.jobs, self.log, self.left, self.calls = runs, jobs, log, left, []

    def __call__(self, path):
        self.calls.append(path)
        if path == "rate_limit":
            return json.dumps({"resources": {"core": {"remaining": self.left}}})
        if path.endswith("/logs"):
            if isinstance(self.log, Exception):
                raise self.log
            return self.log
        if "/jobs" in path:
            return json.dumps({"jobs": self.jobs})
        if "/workflows/" in path:
            return json.dumps({"workflow_runs": self.runs})
        return json.dumps(dict(self.runs[0], run_attempt=int(path.rsplit("/", 1)[1])))


class LogTests(unittest.TestCase):
    """What is read from a job's log."""

    def test_times_counts_and_slow_tests(self):
        """The build, the run, and only the slow tests, each failure once."""
        cpu, runs = ci.parse_log(LOG)
        self.assertEqual(cpu, "Test CPU 9000")
        self.assertEqual(len(runs), 1)
        self.assertEqual(runs[0]["build"][1], 80.0)
        self.assertEqual((runs[0]["tests"], runs[0]["failed"], runs[0]["seconds"]), (3, 1, 21.0))
        self.assertEqual([(t["test"], t["status"]) for t in runs[0]["slow"]], [("slow::one", "PASS"), ("bad", "FAIL")])

    def test_an_unfinished_run_is_left_out(self):
        """A cancelled job's log has no summary, so it has no test time."""
        self.assertEqual(ci.parse_log(LOG.split("\n     ")[0].split("2026-12-16T10:01:52")[0])[1], [])


class SpanTests(unittest.TestCase):
    """One attempt as spans."""

    def spans(self, run=None, jobs=JOBS):
        """The spans of one attempt, by name."""
        found = ci.spans_of(devtel.span, "me/repo", run or a_run(), jobs, {11: LOG})
        return found, {span["name"]: span for span in found}

    def test_run_jobs_steps_and_tests_nest(self):
        """Each span hangs under the right one, and the run ends with its last job."""
        found, by_name = self.spans()
        run, shard = by_name["CI run"], by_name["Coverage tests (1/2)"]
        self.assertEqual(int(run["endTimeUnixNano"]) - int(run["startTimeUnixNano"]), 12 * 60 * 10**9)
        self.assertEqual(shard["parentSpanId"], run["spanId"])
        self.assertEqual(attributes_of(shard)["loom.ci.job"], "Coverage tests")
        self.assertEqual(attributes_of(shard)["loom.ci.cpu"], "Test CPU 9000")
        self.assertEqual(by_name["test run"]["parentSpanId"], shard["spanId"])
        self.assertEqual(by_name["slow::one"]["parentSpanId"], by_name["test run"]["spanId"])
        self.assertEqual(len({span["spanId"] for span in found}), len(found))

    def test_skipped_jobs_empty_steps_and_control_characters_go(self):
        """What never ran is left out, and no name can change the terminal."""
        _found, by_name = self.spans()
        self.assertNotIn("Code metrics", by_name)
        self.assertNotIn("Nothing", by_name)
        self.assertIn("Tests[31m", by_name)

    def test_ids_are_stable(self):
        """Importing a run again gives the same spans."""
        self.assertEqual(self.spans()[0], self.spans()[0])

    def test_a_rerun_of_some_jobs_is_partial(self):
        """Jobs kept from the attempt before are not counted again."""
        run = dict(a_run(attempt=2), run_started_at="2026-12-16T10:09:00Z")
        _found, by_name = self.spans(run)
        self.assertNotIn("Coverage tests (1/2)", by_name)
        self.assertEqual(attributes_of(by_name["CI run"])["loom.ci.partial"], True)


class ImportTests(unittest.TestCase):
    """Which runs are read."""

    def read(self, github, known=()):
        """Run the import for one day; returns (its result, what it wrote)."""
        written = []
        return ci.import_runs(devtel.span, "me/repo", 1, set(known), written.append, github), written

    def test_unfinished_and_known_runs_are_skipped(self):
        """A run still going waits for the next import, and a stored one is not read."""
        github = FakeGitHub([a_run(1), a_run(2, status="in_progress"), a_run(3)])
        result, written = self.read(github, known=[("1", 1)])
        self.assertEqual((result, len(written)), ((1, 0, False), 1))
        self.assertEqual(attributes_of(written[0][0])["cicd.pipeline.run.id"], "3")
        self.assertFalse([call for call in github.calls if "/runs/1/" in call or "/runs/2/" in call])

    def test_every_attempt_is_read(self):
        """A run that was run again gives a trace for each attempt."""
        result, written = self.read(FakeGitHub([a_run(1, attempt=2)]))
        self.assertEqual(result, (2, 0, False))
        self.assertEqual(len({spans[0]["traceId"] for spans in written}), 2)

    def test_a_shard_of_any_group_counts_as_the_same_job(self):
        """"Coverage tests (app 1/2)" and "Coverage tests (2/3)" are one job."""
        for name in ("Coverage tests (app 1/2)", "Coverage tests (2/3)", "Coverage tests"):
            self.assertEqual(ci.SHARD.sub("", name), "Coverage tests")
        self.assertEqual(ci.SHARD.sub("", "Loopback capture (audio QA, device capture)"), "Loopback capture (audio QA, device capture)")

    def test_only_test_jobs_logs_are_read(self):
        """The job that merges the shards has no test times."""
        github = FakeGitHub([a_run()])
        self.read(github)
        self.assertEqual([call for call in github.calls if call.endswith("/logs")],
                         ["repos/me/repo/actions/jobs/%d/logs" % number for number in (11, 12)])

    def test_a_deleted_log_keeps_the_job_times(self):
        """GitHub deletes logs after 90 days; the rest of the run is still known."""
        result, written = self.read(FakeGitHub([a_run()], log=ci.Gone("HTTP 410")))
        self.assertEqual(result, (1, 0, False))
        self.assertNotIn("test run", [span["name"] for span in written[0]])

    def test_a_failed_read_stores_nothing(self):
        """A half-read run is not written, so the next import reads it again."""
        self.assertEqual(self.read(FakeGitHub([a_run()], log=RuntimeError("HTTP 502"))), ((0, 1, False), []))

    def test_a_failed_listing_is_counted(self):
        """It ends the import without an exception, so what was read is kept."""
        for error in (RuntimeError("HTTP 502"), ci.Gone("HTTP 404")):
            def github(path, error=error):
                if path == "rate_limit":
                    return json.dumps({"resources": {"core": {"remaining": 5000}}})
                raise error

            self.assertEqual(self.read(github), ((0, 1, False), []))

    def test_the_rate_limit_stops_the_import(self):
        """It stops, says so, and writes no half-read run."""
        result, written = self.read(FakeGitHub([a_run()], log=ci.RateLimited("rate limit")))
        self.assertEqual((result, written), ((0, 0, True), []))

    def test_it_leaves_requests_for_others(self):
        """Near the limit it reads nothing more."""
        github = FakeGitHub([a_run()], left=ci.RESERVE - 1)
        self.assertEqual(self.read(github), ((0, 0, True), []))
        self.assertEqual(github.calls, ["rate_limit"])


@unittest.skipUnless(shutil.which("mise"), "needs mise to run DuckDB")
class ArchiveTests(StoreTestCase):
    """The archive and the report, from made-up runs."""

    def setUp(self):
        """Put two attempts of one run in the spool, and no transcripts."""
        super().setUp()
        os.environ["KUDELMA_DEVTEL_CLAUDE_PROJECTS"] = os.path.join(self.dir, "none")
        self.write()

    def write(self):
        """Spool a passed run of 12 minutes, and a cancelled one of 50."""
        longer = [JOBS[0], JOBS[1], job(13, "Coverage", 10, 50)]
        for run, jobs in ((a_run(1), JOBS), (a_run(2, conclusion="cancelled"), longer)):
            spans = ci.spans_of(devtel.span, "me/repo", run, jobs, {11: LOG})
            devtel.write_spool("ci", devtel.traces_line("ci", {}, spans))

    def query(self, sql):
        """Rows of a query against the archive."""
        return json.loads(devtel.run_duckdb(sql, json_output=True) or "[]")

    def test_importing_twice_adds_nothing(self):
        """The same run read again gives no second row in any view."""
        counts = []
        for _ in range(2):
            devtel.import_all(quiet=True)
            counts.append(self.query(
                "select (select count(*) from devtel_ci_runs) as runs, (select count(*) from devtel_ci_jobs) as jobs, "
                "(select count(*) from devtel_ci_steps) as steps, (select count(*) from devtel_ci_tests) as tests;"))
            self.write()
        self.assertEqual(counts[0], [{"runs": 2, "jobs": 6, "steps": 6, "tests": 4}])
        self.assertEqual(counts[0], counts[1])

    def test_the_report_counts_only_runs_that_passed(self):
        """Every section prints, a cancelled run adds no time, and a branch filters."""
        with mock.patch("sys.stdout") as out:
            devtel.report(36500, ci_only=True)
            text = "".join(call.args[0] for call in out.write.call_args_list)
        self.assertIn("slow::one", text)
        self.assertIn("Test CPU 9000", text)
        self.assertNotIn("Sessions and agents", text)
        row = next(line for line in text.splitlines() if "pull_request" in line)
        cells = [cell.strip() for cell in row.strip("│ ").split("│")]
        # Event, passed, median, 90th percentile, runner minutes, longest
        # wait, failed, cancelled.
        self.assertEqual(cells[:4] + cells[6:], ["pull_request", "1", "12.0", "12.0", "0", "1"])
        with mock.patch("sys.stdout") as out:
            devtel.report(36500, ci_only=True, branch="it's another")
            text = "".join(call.args[0] for call in out.write.call_args_list)
        self.assertNotIn("slow::one", text)

    def test_the_trace_viewer_leaves_ci_out(self):
        """The export has the CI spans; the viewer's copy does not."""
        path = os.path.join(self.dir, "out.jsonl")
        self.assertEqual(devtel.export_otlp(path, 36500, with_ci=False), 0)
        self.assertGreater(devtel.export_otlp(path, 36500), 0)


if __name__ == "__main__":
    unittest.main()
