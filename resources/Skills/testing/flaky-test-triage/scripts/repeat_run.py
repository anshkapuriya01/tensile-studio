#!/usr/bin/env python3
"""Run a test command many times and report how often it fails.

Use it to confirm a test is flaky, measure the failure rate, and prove a fix
(e.g. 0 failures in 50 runs where there were 7 before). Standard library only,
no network access. Output of each failing run is saved to a log directory.

Examples:
  repeat_run.py -n 30 -- npx vitest run src/cart.test.ts
  repeat_run.py -n 50 --stop-on-fail -- pytest tests/test_sync.py::test_merge -x -q
  repeat_run.py -n 20 --parallel 4 -- cargo test --quiet merge_
  repeat_run.py -n 20 -- pytest --randomly-seed={i}      # new order each run
  repeat_run.py -n 20 --env SEED={i} -- node test.js

'{i}' in --env values or in the command is replaced by the run number.
Exit code 0 if every run passed, 1 if any run failed, 2 on usage errors.
"""
import argparse
import concurrent.futures as cf
import os
import subprocess
import sys
import time


def run_once(i, command, env_pairs, timeout, log_dir):
    env = os.environ.copy()
    for pair in env_pairs:
        key, _, value = pair.partition("=")
        env[key] = value.replace("{i}", str(i))
    cmd = [part.replace("{i}", str(i)) for part in command]
    start = time.monotonic()
    try:
        proc = subprocess.run(cmd, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, timeout=timeout)
        code, out = proc.returncode, proc.stdout
    except subprocess.TimeoutExpired as exc:
        code, out = "timeout", (exc.stdout or b"") + b"\n[repeat_run] TIMEOUT\n"
    except FileNotFoundError:
        print(f"command not found: {cmd[0]}", file=sys.stderr)
        sys.exit(2)
    elapsed = time.monotonic() - start
    log_path = None
    if code != 0:
        log_path = os.path.join(log_dir, f"run_{i:04d}.log")
        with open(log_path, "wb") as fh:
            fh.write(out)
    return i, code, elapsed, log_path, out


def last_lines(blob, n=15):
    text = blob.decode("utf-8", errors="replace").rstrip().splitlines()
    return "\n".join("    " + line for line in text[-n:])


def main():
    p = argparse.ArgumentParser(
        description="Run a command N times and report the failure rate.",
        epilog="Put the command after a literal '--'.")
    p.add_argument("-n", "--runs", type=int, default=20, help="number of runs (default 20)")
    p.add_argument("--parallel", type=int, default=1,
                   help="concurrent runs (default 1). Parallel runs add load, "
                        "which helps surface timing races, but tests that share "
                        "ports, files or databases will collide.")
    p.add_argument("--stop-on-fail", action="store_true", help="stop at the first failure")
    p.add_argument("--timeout", type=float, default=None, help="seconds per run before it counts as failed")
    p.add_argument("--env", action="append", default=[], metavar="KEY=VALUE",
                   help="extra environment variable; '{i}' becomes the run number (repeatable)")
    p.add_argument("--log-dir", default=None, help="where failing run logs go (default $TMPDIR/repeat_run_<ts>)")
    p.add_argument("--quiet", action="store_true", help="do not print the tail of failing runs")
    p.add_argument("command", nargs=argparse.REMAINDER)
    args = p.parse_args()

    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        p.error("no command given; put it after '--'")
    if args.runs < 1 or args.parallel < 1:
        p.error("--runs and --parallel must be >= 1")
    for pair in args.env:
        if "=" not in pair:
            p.error(f"--env expects KEY=VALUE, got {pair!r}")

    base = os.environ.get("TMPDIR") or "/tmp"
    log_dir = args.log_dir or os.path.join(base, f"repeat_run_{int(time.time())}")
    os.makedirs(log_dir, exist_ok=True)

    print(f"[repeat_run] {args.runs} runs of: {' '.join(command)}")
    results = []
    with cf.ThreadPoolExecutor(max_workers=args.parallel) as pool:
        pending = {pool.submit(run_once, i, command, args.env, args.timeout, log_dir)
                   for i in range(1, args.runs + 1)}
        try:
            for fut in cf.as_completed(pending):
                i, code, elapsed, log_path, out = fut.result()
                results.append((i, code, elapsed, log_path))
                status = "PASS" if code == 0 else f"FAIL ({code})"
                print(f"run {i:>4}: {status:<12} {elapsed:6.1f}s"
                      + (f"  log: {log_path}" if log_path else ""))
                if code != 0 and not args.quiet and out.strip():
                    print(last_lines(out))
                if code != 0 and args.stop_on_fail:
                    for f in pending:
                        f.cancel()
                    break
        except KeyboardInterrupt:
            for f in pending:
                f.cancel()
            print("[repeat_run] interrupted")

    failed = [r for r in results if r[1] != 0]
    times = sorted(r[2] for r in results)
    print("-" * 60)
    print(f"runs completed : {len(results)}")
    print(f"failures       : {len(failed)}"
          + (f" ({100.0 * len(failed) / len(results):.1f}%)" if results else ""))
    if times:
        print(f"duration       : min {times[0]:.1f}s  median {times[len(times)//2]:.1f}s  max {times[-1]:.1f}s")
    if failed:
        print(f"failing runs   : {', '.join(str(r[0]) for r in sorted(failed))}")
        print(f"logs           : {log_dir}")
    print("RESULT:", "FLAKY/FAILING" if failed else "STABLE")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
