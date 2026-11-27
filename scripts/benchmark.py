#!/usr/bin/env python3
"""Measure local table throughput. Workers run independent six-bot tables."""

import argparse
import concurrent.futures
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HANDS_PER_BLOCK = 120
TARGET = 2_000_000


def positive_int(text):
    value = int(text)
    if value < 1:
        raise argparse.ArgumentTypeError("must be positive")
    return value


def benchmark(runner, bots, blocks, seed):
    command = [
        str(runner),
        "simulate",
        "--blocks",
        str(blocks),
        "--seed",
        str(seed),
    ]
    for bot in bots:
        command.extend(("--bot", bot))
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode:
        raise RuntimeError(
            result.stderr.strip() or f"runner exited {result.returncode}"
        )
    rows = [line.split("\t") for line in result.stdout.splitlines()[1:]]
    hands = blocks * HANDS_PER_BLOCK
    if (
        len(rows) != 6
        or any(len(row) < 5 or int(row[2]) != hands for row in rows)
        or sum(int(row[3]) for row in rows) != 0
    ):
        raise RuntimeError("invalid six-seat scores or failed chip conservation")
    return hands, sum(int(row[5]) for row in rows if len(row) > 5)


def batches(blocks, limit):
    while blocks:
        next_batch = min(blocks, limit)
        yield next_batch
        blocks -= next_batch


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=Path("target/release/pokerbots"))
    parser.add_argument("--python-bundle", type=Path, default=Path("starters/python"))
    parser.add_argument("--native-bundle", type=Path, default=Path("starters/cpp"))
    parser.add_argument(
        "--profile",
        choices=["builtin", "mixed", "mostly-python", "python", "native"],
        default="mostly-python",
    )
    parser.add_argument(
        "--hands",
        type=positive_int,
        default=12_000,
        help="total table hands, rounded up to 120",
    )
    parser.add_argument("--workers", type=positive_int, default=1)
    parser.add_argument(
        "--batch-blocks",
        type=positive_int,
        default=250,
        help="number of blocks in each independent CLI invocation",
    )
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()
    if not 0 <= args.seed < 2**64:
        parser.error("--seed must be an unsigned 64-bit integer")

    python = f"bundle:{args.python_bundle.resolve()}"
    native = f"bundle:{args.native_bundle.resolve()}"
    bots = {
        "builtin": ["call"] * 6,
        "mixed": [python, python, native, "call", "raise", "fold"],
        "mostly-python": [python] * 5 + [native],
        "python": [python] * 6,
        "native": [native] * 6,
    }[args.profile]
    blocks = (args.hands + HANDS_PER_BLOCK - 1) // HANDS_PER_BLOCK
    if args.workers > blocks:
        parser.error("--workers cannot exceed the number of 120-hand blocks")
    # Keep workers occupied on small runs without creating short tail jobs on large runs.
    batch_limit = min(args.batch_blocks, (blocks + args.workers - 1) // args.workers)
    hands = substitutions = 0
    started = time.monotonic()
    try:
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
            pending = {
                pool.submit(
                    benchmark,
                    args.runner.resolve(),
                    bots,
                    batch,
                    (args.seed + index) % 2**64,
                )
                for index, batch in enumerate(batches(blocks, batch_limit))
            }
            for job in concurrent.futures.as_completed(pending):
                played, failed_decisions = job.result()
                hands += played
                substitutions += failed_decisions
                if blocks > batch_limit:
                    elapsed = time.monotonic() - started
                    print(
                        f"{hands:,} hands in {elapsed:.1f}s",
                        file=sys.stderr,
                        flush=True,
                    )
    except (OSError, RuntimeError, ValueError) as error:
        parser.exit(1, f"benchmark failed: {error}\n")

    seconds = time.monotonic() - started
    rate = hands / seconds
    print(
        json.dumps(
            {
                "profile": args.profile,
                "workers": args.workers,
                "logical_cpus_visible": os.cpu_count(),
                "table_hands": hands,
                "seconds": round(seconds, 3),
                "hands_per_second": round(rate, 3),
                "estimated_hours_for_two_million": round(TARGET / rate / 3600, 3),
                "substitutions": substitutions,
            },
            indent=2,
        )
    )
    if substitutions:
        print(
            "Bot substitutions affected this run. Check the test workload before using the estimate.",
            file=sys.stderr,
        )


if __name__ == "__main__":
    main()
