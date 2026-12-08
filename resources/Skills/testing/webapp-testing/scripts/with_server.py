#!/usr/bin/env python3
"""Start one or more local servers, wait until their ports accept connections,
run a command (usually a Playwright check script), then stop the servers.

Standard library only. Only ever connects to localhost / 127.0.0.1.

Examples:
  with_server.py --server "npm run dev" --port 5173 -- python check.py
  with_server.py --server "cd api && uvicorn main:app --port 8000" --port 8000 \
                 --server "cd web && npm run dev" --port 5173 -- python check.py
  with_server.py --port 3000 -- python check.py      # server already running

Exit code is the exit code of the command, or 2 if a server failed to start.
"""
import argparse
import os
import signal
import socket
import subprocess
import sys
import time

LOCAL_HOSTS = {"localhost", "127.0.0.1", "::1"}


def port_open(host, port, timeout=0.5):
    try:
        with socket.create_connection((host, port), timeout=timeout):
            return True
    except OSError:
        return False


def wait_for_port(host, port, timeout, proc=None, log_path=None):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if port_open(host, port):
            return True
        if proc is not None and proc.poll() is not None:
            print(f"[with_server] server for port {port} exited early "
                  f"with code {proc.returncode}", file=sys.stderr)
            if log_path:
                tail_log(log_path)
            return False
        time.sleep(0.25)
    print(f"[with_server] timed out after {timeout}s waiting for "
          f"{host}:{port}", file=sys.stderr)
    if log_path:
        tail_log(log_path)
    return False


def tail_log(path, lines=40):
    try:
        with open(path, "r", errors="replace") as fh:
            content = fh.readlines()[-lines:]
        print(f"[with_server] last {len(content)} lines of {path}:", file=sys.stderr)
        sys.stderr.write("".join(content))
    except OSError:
        pass


def stop(proc):
    if proc.poll() is not None:
        return
    try:
        # Servers started through a shell spawn children (node, vite...).
        # Kill the whole process group so nothing is left on the port.
        os.killpg(proc.pid, signal.SIGTERM)
    except (ProcessLookupError, PermissionError):
        return
    try:
        proc.wait(timeout=8)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass


def main():
    parser = argparse.ArgumentParser(
        description="Start local server(s), wait for their ports, run a command, "
                    "then shut the servers down.",
        epilog="Put the command to run after a literal '--'. Pair each --server "
               "with a --port in the same order. Extra --port values without a "
               "--server are only waited on (for servers that are already running).",
    )
    parser.add_argument("--server", action="append", default=[],
                        help="shell command that starts a server (repeatable)")
    parser.add_argument("--port", action="append", type=int, default=[],
                        help="port to wait for (repeatable, same order as --server)")
    parser.add_argument("--host", default="127.0.0.1",
                        help="host to probe; must be local (default 127.0.0.1)")
    parser.add_argument("--timeout", type=float, default=60.0,
                        help="seconds to wait for each port (default 60)")
    parser.add_argument("--log-dir", default=None,
                        help="directory for server logs (default: $TMPDIR)")
    parser.add_argument("--keep-running", action="store_true",
                        help="do not stop the servers after the command finishes")
    parser.add_argument("command", nargs=argparse.REMAINDER,
                        help="command to run after '--'")
    args = parser.parse_args()

    if args.host not in LOCAL_HOSTS:
        parser.error("--host must be localhost, 127.0.0.1 or ::1")
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no command given; put it after '--'")
    if len(args.server) > len(args.port):
        parser.error("every --server needs a matching --port")

    log_dir = args.log_dir or os.environ.get("TMPDIR") or "/tmp"
    os.makedirs(log_dir, exist_ok=True)
    procs = []
    exit_code = 2
    try:
        for i, port in enumerate(args.port):
            if i < len(args.server):
                if port_open(args.host, port):
                    print(f"[with_server] port {port} is already in use; refusing "
                          f"to start '{args.server[i]}'. Stop the other process or "
                          f"drop this --server to reuse it.", file=sys.stderr)
                    return 2
                log_path = os.path.join(log_dir, f"with_server_{port}.log")
                log = open(log_path, "w")
                print(f"[with_server] starting: {args.server[i]} (log: {log_path})",
                      file=sys.stderr)
                proc = subprocess.Popen(args.server[i], shell=True, stdout=log,
                                        stderr=subprocess.STDOUT,
                                        start_new_session=True)
                procs.append(proc)
                ok = wait_for_port(args.host, port, args.timeout, proc, log_path)
            else:
                ok = wait_for_port(args.host, port, args.timeout)
            if not ok:
                return 2
            print(f"[with_server] {args.host}:{port} is ready", file=sys.stderr)

        print(f"[with_server] running: {' '.join(command)}", file=sys.stderr)
        exit_code = subprocess.call(command)
        print(f"[with_server] command exited with {exit_code}", file=sys.stderr)
        return exit_code
    except KeyboardInterrupt:
        return 130
    finally:
        if not args.keep_running:
            for proc in procs:
                stop(proc)


if __name__ == "__main__":
    sys.exit(main())
