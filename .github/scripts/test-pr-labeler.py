#!/usr/bin/env python3
"""Exercise the real Bash label owners against a controlled GitHub CLI boundary.

No network, repository labels or credentials are used. These are command/error
regressions, not evidence that the hosted workflow has run the changed scripts.
"""

import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
BOOTSTRAP = HERE / "create-labels.sh"
CLASSIFIER = HERE / "pr-labeler.sh"


def fixture_gh(args):
    path = Path(os.environ["LABEL_FIXTURE_STATE"])
    state = json.loads(path.read_text())
    state["calls"].append(args)
    try:
        if args[:2] == ["api", "repos/example/project/pulls/3"]:
            print(json.dumps({"user": {"login": "author"}, "changed_files": state["file_count"]}))
        elif args[:2] == ["api", "repos/example/project/pulls/3/files?per_page=100"]:
            assert args[2:] == ["--paginate", "--slurp"], args
            print(json.dumps(state["pages"]))
        elif args[:4] == ["api", "--method", "GET", "search/issues"]:
            if state.get("search_error"):
                print("Search refused", file=sys.stderr)
                return 1
            print(json.dumps({"total_count": 8, "incomplete_results": state.get("incomplete", False)}))
        elif args[:2] == ["api", "repos/example/project/labels?per_page=100"]:
            assert args[2:] == ["--paginate", "--slurp"], args
            print(json.dumps([[{"name": name} for name in state["labels"]]]))
        elif args[:2] == ["label", "create"]:
            name = args[2]
            assert args[3:5] == ["--repo", "example/project"], args
            assert "--force" not in args, "CI must not overwrite operator label metadata"
            failure = state.get("create_failure")
            if failure != "absent":
                state["labels"][name] = {"color": args[args.index("--color") + 1]}
            if failure:
                print("Create acknowledgement lost", file=sys.stderr)
                return 1
        elif args[:2] == ["pr", "view"]:
            assert args[2:5] == ["3", "--repo", "example/project"], args
            print("\n".join(state["pr_labels"]))
        elif args[:2] == ["pr", "edit"]:
            assert args[2:5] == ["3", "--repo", "example/project"], args
            operation, name = args[5:]
            if operation == "--add-label":
                if state.get("add_error"):
                    print("Adding label refused", file=sys.stderr)
                    return 1
                assert name in state["labels"], name
                state["pr_labels"].append(name)
            elif operation == "--remove-label":
                if state.get("remove_error"):
                    print("Removing label refused", file=sys.stderr)
                    return 1
                state["pr_labels"].remove(name)
            else:
                raise AssertionError(args)
        else:
            raise AssertionError(f"Unexpected GitHub command: {args}")
        return 0
    finally:
        path.write_text(json.dumps(state))


class LabelRegression(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="brassclaw-label-regression-")
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.path = self.root / "state.json"
        gh = self.root / "gh"
        gh.write_text("#!/bin/sh\nexec " + shlex.join([
            sys.executable, str(Path(__file__).resolve()), "--fixture-gh"
        ]) + ' "$@"\n')
        gh.chmod(0o700)
        # The real bootstrap remains the only production taxonomy owner.
        names = re.findall(r'^create "((?:size|risk|contributor): [^"]+)"', BOOTSTRAP.read_text(), re.M)
        self.state = {"calls": [], "labels": {name: {"color": "operator-owned"} for name in names},
                      "pr_labels": ["size: S", "scope: docs"], "file_count": 1,
                      "pages": [[{"filename": "src/main.rs", "changes": 800}]]}

    def run_owner(self, owner=CLASSIFIER, *args):
        self.path.write_text(json.dumps(self.state))
        environment = dict(os.environ, PATH=str(self.root) + os.pathsep + os.environ["PATH"],
                           LABEL_FIXTURE_STATE=str(self.path), REPO="example/project", PR_NUMBER="3")
        environment.pop("GH_TOKEN", None)
        environment.pop("GITHUB_TOKEN", None)
        result = subprocess.run(["bash", str(owner), *args], env=environment,
                                text=True, capture_output=True)
        self.state = json.loads(self.path.read_text())
        return result

    def mutations(self):
        return [call for call in self.state["calls"] if call[:2] in (["label", "create"], ["pr", "edit"])]

    def test_multiple_file_pages_and_existing_operator_labels(self):
        self.state["pages"] = [[{"filename": "src/a.rs", "changes": 490}],
                               [{"filename": "src/b.rs", "changes": 20},
                                {"filename": "guide.md", "changes": 1000},
                                {"filename": "tests/case.rs", "changes": 1000}]]
        self.state["file_count"] = 4
        result = self.run_owner()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("510 changed lines", result.stdout)
        self.assertEqual(set(self.state["pr_labels"]),
                         {"size: XL", "scope: docs", "risk: low", "contributor: experienced"})
        self.assertTrue(all(value["color"] == "operator-owned" for value in self.state["labels"].values()))
        self.assertFalse(any(call[:2] == ["label", "create"] for call in self.mutations()))
        edits = [call for call in self.mutations() if call[:2] == ["pr", "edit"]]
        self.assertEqual(edits[0][-2:], ["--add-label", "size: XL"])
        self.assertEqual(edits[1][-2:], ["--remove-label", "size: S"])

    def test_missing_label_created_once_with_existing_taxonomy(self):
        del self.state["labels"]["size: XL"]
        result = self.run_owner()
        self.assertEqual(result.returncode, 0, result.stderr)
        creates = [call for call in self.mutations() if call[:2] == ["label", "create"]]
        self.assertEqual(len(creates), 1)
        self.assertEqual(creates[0][2], "size: XL")

    def test_manual_risk_and_unrelated_labels_preserved(self):
        self.state["pr_labels"] += ["risk: manual", "risk: high"]
        result = self.run_owner()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("risk: high", self.state["pr_labels"])
        self.assertIn("risk: manual", self.state["pr_labels"])
        self.assertFalse(any(call[-1].startswith("risk:") for call in self.mutations()))

    def test_incomplete_or_failed_metadata_causes_no_mutations(self):
        for field in ("search_error", "incomplete"):
            with self.subTest(field=field):
                self.state["calls"] = []
                self.state[field] = True
                result = self.run_owner()
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.mutations(), [])
                del self.state[field]

    def test_partial_or_malformed_file_pages_cause_no_mutations(self):
        for change in (None, -1, 0.5, "4"):
            with self.subTest(change=change):
                self.state["calls"] = []
                self.state["pages"][0][0]["changes"] = change
                result = self.run_owner()
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.mutations(), [])
        self.state["pages"][0][0]["changes"] = 8
        self.state["file_count"] = 2
        result = self.run_owner()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.mutations(), [])

    def test_failed_add_preserves_old_label_and_is_visible(self):
        self.state["add_error"] = True
        result = self.run_owner()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Adding label refused", result.stderr)
        self.assertIn("size: S", self.state["pr_labels"])
        self.assertFalse(any("--remove-label" in call for call in self.mutations()))

    def test_failed_removal_is_visible_after_new_label_confirmed(self):
        self.state["remove_error"] = True
        result = self.run_owner()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Removing label refused", result.stderr)
        self.assertTrue({"size: S", "size: XL"}.issubset(self.state["pr_labels"]))

    def test_unknown_create_ack_is_resolved_without_replaying(self):
        del self.state["labels"]["size: XL"]
        self.state["create_failure"] = "committed"
        result = self.run_owner()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Create acknowledgement lost", result.stderr)
        self.assertEqual(sum(call[:2] == ["label", "create"] for call in self.mutations()), 1)

    def test_failed_create_without_original_stops_before_pr_edits(self):
        del self.state["labels"]["size: XL"]
        self.state["create_failure"] = "absent"
        result = self.run_owner()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Required label is still absent", result.stderr)
        self.assertEqual(sum(call[:2] == ["label", "create"] for call in self.mutations()), 1)
        self.assertFalse(any(call[:2] == ["pr", "edit"] for call in self.mutations()))

    def test_invalid_repo_is_rejected_before_api(self):
        result = self.run_owner(BOOTSTRAP, "--repo", "example/project/extra", "--missing-only")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.state["calls"], [])


if __name__ == "__main__":
    if sys.argv[1:2] == ["--fixture-gh"]:
        raise SystemExit(fixture_gh(sys.argv[2:]))
    unittest.main()
