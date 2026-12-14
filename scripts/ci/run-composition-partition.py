#!/usr/bin/env python3
"""Partition the complete Cargo/libtest inventory without changing test limits."""

import argparse
import json
from pathlib import Path
import re
import shlex
import subprocess


def run_partition(prefix, index, count):
    if count < 1 or not 0 <= index < count:
        raise ValueError("partition index must be in [0, positive partition count)")
    # Cargo compiles every applicable target before listing. Failures here must
    # not become an empty successful selection. stderr retains Cargo diagnostics.
    listing = subprocess.run(
        [*prefix, "--list", "--format", "terse"],
        stdout=subprocess.PIPE, text=True, check=True,
    )
    names = sorted({match[1] for line in listing.stdout.splitlines()
                    if (match := re.fullmatch(r"(.+): (?:test|benchmark)", line))})
    if not names:
        raise ValueError("no libtest cases discovered across Cargo targets")
    selected = names[index::count]
    print(json.dumps({"partition": index, "partitions": count,
                      "discovered_names": len(names), "selected_names": selected}), flush=True)
    if not selected:
        return 0
    # Exact positive filters avoid substring collisions. Identical names in
    # different targets stay in the same partition and execute in each target.
    # Existing ignored tests stay ignored. No fail-fast: retain all case results.
    return subprocess.run([
        *prefix, "--exact", "--test-threads=1", "--nocapture", *selected,
    ]).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--partition", type=int, required=True)
    parser.add_argument("--partitions", type=int, required=True)
    args = parser.parse_args()
    if args.partitions < 1 or not 0 <= args.partition < args.partitions:
        parser.error("partition index must be in [0, positive partition count)")
    feature_owner = Path(__file__).with_name("package-feature-flags.sh")
    flags = shlex.split(subprocess.check_output(
        [str(feature_owner), "brassclaw_reborn_composition"], text=True,
    ))
    prefix = ["cargo", "test", "--locked", "-p", "brassclaw_reborn_composition",
              *flags, "--all-targets", "--no-fail-fast", "--"]
    return run_partition(prefix, args.partition, args.partitions)


if __name__ == "__main__":
    raise SystemExit(main())
