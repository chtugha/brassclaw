#!/usr/bin/env python3
"""Exercise the actual trusted label selectors without network or credentials."""

import json
import os
import shlex
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
REPO = "example/project"
SHA = "a" * 40


def run_block(path, step_name):
    lines = path.read_text().splitlines()
    start = next(i for i, line in enumerate(lines) if line.strip() == f"- name: {step_name}")
    start = next(i for i in range(start, len(lines)) if lines[i] == "        run: |") + 1
    block = []
    for line in lines[start:]:
        if not line.startswith("          "):
            break
        block.append(line[10:])
    return "\n".join(block) + "\n"


class LabelSelectorTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="label-selector-")
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.event = self.directory / "event.json"
        self.output = self.directory / "output"
        self.calls = self.directory / "calls.json"
        self.response = self.directory / "response.json"
        self.response.write_text("[]")
        gh = self.directory / "gh"
        gh.write_text("#!/bin/sh\nexec " + shlex.quote(sys.executable) + " "
                      + shlex.quote(str(Path(__file__).resolve())) + ' --fixture-gh "$@"\n')
        gh.chmod(0o700)
        self.env = dict(os.environ, PATH=str(self.directory) + os.pathsep + os.environ["PATH"],
                        REPO=REPO, GITHUB_EVENT_PATH=str(self.event), GITHUB_OUTPUT=str(self.output),
                        LABEL_TEST_CALLS=str(self.calls), LABEL_TEST_RESPONSE=str(self.response))
        for name in ("GH_TOKEN", "GITHUB_TOKEN"):
            self.env.pop(name, None)
        self.classify = ROOT / ".github/workflows/pr-label-classify.yml"
        self.scope = ROOT / ".github/workflows/pr-label-scope.yml"
        self.source = run_block(self.classify, "Select current pull requests")

    def run_selector(self, kind, event):
        self.env["GITHUB_EVENT_NAME"] = kind
        self.event.write_text(json.dumps({"repository": {"full_name": REPO}, **event}))
        result = subprocess.run([sys.executable, "-c", self.source], env=self.env,
                                capture_output=True, text=True)
        output = self.output.read_text() if self.output.exists() else ""
        calls = json.loads(self.calls.read_text()) if self.calls.exists() else []
        return result, output, calls

    @staticmethod
    def pr(number=3, *, repo=REPO, sha=SHA, state="open"):
        return {"number": number, "state": state, "head": {"sha": sha, "repo": {"full_name": "external/fork"}},
                "base": {"repo": {"full_name": repo}}}

    def test_both_workflows_use_the_same_trust_selector(self):
        self.assertEqual(self.source, run_block(self.scope, "Select current pull requests"))

    def test_same_repository_event_needs_no_api_or_checkout(self):
        pr = self.pr()
        pr["head"]["repo"]["full_name"] = REPO
        result, output, calls = self.run_selector("pull_request", {"number": 3, "pull_request": pr})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "prs=[3]\n")
        self.assertEqual(calls, [])

    def test_direct_fork_event_is_refused_before_any_api(self):
        result, output, calls = self.run_selector("pull_request", {"number": 3, "pull_request": self.pr()})
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((output, calls), ("", []))

    def test_trusted_workflow_pages_deduplicate_only_current_open_target_prs(self):
        self.response.write_text(json.dumps([[self.pr(), self.pr(4), self.pr(5, state="closed")],
                                             [self.pr(), self.pr(6, repo="other/repo"), self.pr(7, sha="b" * 40)]]))
        result, output, calls = self.run_selector("workflow_run", {"workflow_run": {"event": "pull_request", "head_sha": SHA}})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "prs=[3, 4]\n")
        self.assertEqual(calls, [["api", f"repos/{REPO}/commits/{SHA}/pulls", "--paginate", "--slurp"]])

    def test_stale_workflow_has_no_write_target(self):
        self.response.write_text(json.dumps([[self.pr(sha="b" * 40)]]))
        result, output, _ = self.run_selector("workflow_run", {"workflow_run": {"event": "pull_request", "head_sha": SHA}})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "prs=[]\n")

    def test_non_pr_workflow_is_refused_without_api(self):
        result, output, calls = self.run_selector("workflow_run", {"workflow_run": {"event": "push", "head_sha": SHA}})
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((output, calls), ("", []))

    def test_invalid_commit_cannot_become_an_api_path(self):
        result, output, calls = self.run_selector("workflow_run", {"workflow_run": {"event": "pull_request", "head_sha": "../other"}})
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((output, calls), ("", []))

    def test_api_failure_cannot_publish_a_target(self):
        self.env["LABEL_TEST_FAIL"] = "1"
        result, output, calls = self.run_selector("workflow_run", {"workflow_run": {"event": "pull_request", "head_sha": SHA}})
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(output, "")
        self.assertEqual(len(calls), 1)

    def test_validation_survives_python_optimization(self):
        self.env["PYTHONOPTIMIZE"] = "1"
        result, output, calls = self.run_selector("workflow_run", {"workflow_run": {"event": "pull_request", "head_sha": "../other"}})
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((output, calls), ("", []))

    def test_non_integer_pr_number_is_refused(self):
        pr = self.pr()
        pr["head"]["repo"]["full_name"] = REPO
        result, output, calls = self.run_selector("pull_request", {"number": True, "pull_request": pr})
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((output, calls), ("", []))

    def run_scope(self, labels, **flags):
        self.response.write_text(json.dumps(labels))
        self.env.update(LABEL_TEST_SCOPE="1", **flags)
        source = run_block(self.scope, "Ensure DB MIGRATION label exists")
        result = subprocess.run(["bash", "-e", "-o", "pipefail", "-c", source],
                                env=self.env, capture_output=True, text=True)
        calls = json.loads(self.calls.read_text()) if self.calls.exists() else []
        return result, calls, json.loads(self.response.read_text())

    def test_existing_label_metadata_is_preserved_including_case(self):
        labels = [{"name": "db migration", "color": "operator-owned"}]
        result, calls, after = self.run_scope(labels)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(after, labels)
        self.assertEqual(len(calls), 1)

    def test_failed_scope_read_cannot_create_a_label(self):
        result, calls, _ = self.run_scope([], LABEL_TEST_READ_FAIL="1")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(len(calls), 1)

    def test_malformed_scope_label_data_cannot_create_a_label(self):
        result, calls, after = self.run_scope([{"name": False}])
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(after, [{"name": False}])
        self.assertEqual(len(calls), 1)

    def test_lost_create_ack_is_read_back_without_repeating_creation(self):
        result, calls, after = self.run_scope([], LABEL_TEST_CREATE_FAIL="committed")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(after, [{"name": "DB MIGRATION"}])
        self.assertEqual(sum(call[:2] == ["label", "create"] for call in calls), 1)
        self.assertEqual(len(calls), 3)

    def test_failed_scope_creation_without_a_label_stays_failed(self):
        result, calls, after = self.run_scope([], LABEL_TEST_CREATE_FAIL="absent")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(after, [])
        self.assertEqual(sum(call[:2] == ["label", "create"] for call in calls), 1)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--fixture-gh"]:
        path = Path(os.environ["LABEL_TEST_CALLS"])
        calls = json.loads(path.read_text()) if path.exists() else []
        args = sys.argv[2:]
        calls.append(args)
        path.write_text(json.dumps(calls))
        if os.environ.get("LABEL_TEST_SCOPE"):
            state = Path(os.environ["LABEL_TEST_RESPONSE"])
            labels = json.loads(state.read_text())
            if args[:2] == ["api", f"repos/{REPO}/labels?per_page=100"]:
                if os.environ.get("LABEL_TEST_READ_FAIL"):
                    raise SystemExit(1)
                print(json.dumps([labels]))
            elif args[:2] == ["label", "create"]:
                if os.environ.get("LABEL_TEST_CREATE_FAIL") != "absent":
                    labels.append({"name": "DB MIGRATION"})
                    state.write_text(json.dumps(labels))
                if os.environ.get("LABEL_TEST_CREATE_FAIL"):
                    raise SystemExit(1)
            elif args[:2] == ["api", f"repos/{REPO}/labels/DB%20MIGRATION"]:
                if not labels:
                    raise SystemExit(1)
                print(labels[0]["name"].lower())
            else:
                raise AssertionError(args)
            raise SystemExit(0)
        if os.environ.get("LABEL_TEST_FAIL"):
            raise SystemExit(1)
        print(Path(os.environ["LABEL_TEST_RESPONSE"]).read_text())
    else:
        unittest.main()
