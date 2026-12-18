#!/usr/bin/env python3
"""Recognize changed test code at exact PR endpoints or in the Git index.

This detects test changes, not their adequacy or successful execution. Fix/risk
policy remains in the existing workflow and commit hook.
"""

import argparse
import re
import subprocess
from pathlib import PurePosixPath

from check_no_panics import line_test_contexts


HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@")


def added_lines(patch: str):
    line = None
    for text in patch.splitlines():
        match = HUNK.match(text)
        if match:
            line = int(match.group(1))
        elif line is not None:
            if text.startswith("+"):
                yield line
                line += 1
            elif text.startswith(" "):
                line += 1


def changed_rust_test(source: str, patch: str) -> bool:
    contexts = line_test_contexts(source.splitlines(keepends=True))
    for line in added_lines(patch):
        if not 1 <= line <= len(contexts):
            raise ValueError("diff does not agree with the selected source")
        if contexts[line - 1]:
            return True
    return False


def git(*args: str, cwd=None) -> bytes:
    return subprocess.run(
        ["git", *args], cwd=cwd, check=True, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    ).stdout


def commit(ref: str, cwd=None) -> str:
    return git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}", cwd=cwd).decode().strip()


def changed_tests(*, staged=False, base=None, head=None, cwd=None) -> list[str]:
    if staged:
        if base is not None or head is not None:
            raise ValueError("index and commit comparisons are distinct")
        comparison = ["--cached"]
        source_ref = ""
    else:
        if not base or not head:
            raise ValueError("both comparison endpoints are required")
        source_ref = commit(head, cwd)
        ancestor = git("merge-base", commit(base, cwd), source_ref, cwd=cwd).decode().strip()
        comparison = [ancestor, source_ref]
    names = git("diff", "--no-ext-diff", "--no-textconv", "--name-only", "--diff-filter=ACMR", "-z", *comparison, cwd=cwd)
    found = []
    for encoded in names.split(b"\0"):
        if not encoded:
            continue
        path = encoded.decode("utf-8")
        # Preserve the existing policy for integration tests and their fixtures.
        if PurePosixPath(path).parts[0] == "tests":
            found.append(path)
        elif path.endswith(".rs"):
            source = git("show", f"{source_ref}:{path}", cwd=cwd).decode("utf-8")
            patch = git("diff", "--no-ext-diff", "--no-textconv", "--unified=0", *comparison, "--", path, cwd=cwd).decode("utf-8")
            if changed_rust_test(source, patch):
                found.append(path)
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged", action="store_true", help="Read only the Git index")
    parser.add_argument("--base", help="PR base commit/ref")
    parser.add_argument("--head", help="Exact PR head commit/ref")
    args = parser.parse_args()
    if args.staged == bool(args.base or args.head) or (not args.staged and not (args.base and args.head)):
        parser.error("use --staged, or both --base and --head")
    try:
        paths = changed_tests(staged=args.staged, base=args.base, head=args.head)
    except subprocess.CalledProcessError as error:
        print("Cannot determine regression-test changes: Git failed")
        print(error.stderr.decode("utf-8", errors="replace").rstrip())
        return 2
    except (UnicodeError, ValueError) as error:
        print(f"Cannot determine regression-test changes: {type(error).__name__}")
        return 2
    if not paths:
        print("No regression-test changes found in the selected comparison.")
        return 1
    for path in paths:
        print(f"Test changes found: {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
