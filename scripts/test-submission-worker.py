#!/usr/bin/env python3
"""Run the staff validator against trusted fixtures on a configured Linux worker."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time
from zipfile import ZIP_DEFLATED, ZipFile

DOCKER = ("docker", "--host=unix:///var/run/docker.sock")
FILTER = "label=edu.berkeley.pokerbots.validation"
MANIFEST = 'protocol_version = 1\nruntime = "python3"\nentrypoint = "bot.py"\n'
BOT = """\
import json
import sys
import time
def send(message):
    print(json.dumps(message), flush=True)
for line in sys.stdin:
    message = json.loads(line)
    kind = message["type"]
    if kind == "hello":
        send({"type": "ready", "protocol_version": 1})
    elif kind == "request_action":
        legal = message["legal"]
        action = "check" if legal["can_check"] else "call"
        send({"type":"action", "request_id": message["request_id"], "action":{"kind":action}})
    elif kind == "goodbye":
        break
"""
CLEAN_ROOM = """\
import errno
import os
from pathlib import Path
import socket
import resource
assert resource.getrlimit(resource.RLIMIT_NPROC) == (32, 32)
assert os.geteuid() == 65532
assert {name for _, name in socket.if_nameindex()} <= {"lo"}
assert not Path("/var/run/docker.sock").exists()
assert Path("/proc/gvisor/kernel_is_gvisor").exists()
assert not [key for key in os.environ if key.lower().endswith("_proxy")]
assert "POKERBOTS_VALIDATION_SEED" not in os.environ
for path in ("/probe", "/submission/probe"):
    try:
        Path(path).write_text("probe")
    except OSError as error:
        assert error.errno in (errno.EROFS, errno.EACCES), error
    else:
        raise AssertionError(path)
with open("/tmp/limit", "wb") as scratch:
    try:
        for _ in range(34):
            scratch.write(bytes(1024 * 1024))
    except OSError as error:
        assert error.errno == errno.ENOSPC, error
    else:
        raise AssertionError("scratch limit")
Path("/tmp/limit").unlink()
"""


def make_zip(directory, name, bot, entrypoint="bot.py"):
    path = directory / f"{name}.zip"
    with ZipFile(path, "w", ZIP_DEFLATED) as archive:
        archive.writestr("bot.toml", MANIFEST)
        archive.writestr(entrypoint, bot)
    return path


def containers(*, active=False):
    flags = ["container", "ls", "--quiet", "--filter", FILTER]
    if not active:
        flags.append("--all")
    output = subprocess.check_output((*DOCKER, *flags), text=True, timeout=10)
    return output.split()


def check_result(args, bundle, output, status, stage, reason=None):
    expected_exit = {"passed": 0, "rejected": 1, "worker_error": 2}[status]
    context = (
        bundle.name,
        output.returncode,
        output.stdout[:1024],
        output.stderr[:1024],
    )
    assert output.returncode == expected_exit, context
    assert len(output.stdout.splitlines()) == 1, context
    report = json.loads(output.stdout)
    assert report["status"] == status and report["stage"] == stage, context
    assert report["image_id"] == args.image, context
    assert report["zip_sha256"] == hashlib.sha256(bundle.read_bytes()).hexdigest(), (
        context
    )
    expected_reasons = reason if isinstance(reason, tuple) else (reason,)
    assert report.get("reason") in expected_reasons, context
    assert report.get("hands_played") == (100 if status == "passed" else None), context
    assert len(report.get("stderr_tail", "").encode()) <= 8192, context
    assert not containers(), containers()
    return report


def validate(args, bundle, status, stage, reason=None):
    command = (args.runner, "validate-submission", bundle, "--image", args.image)
    output = subprocess.run(command, capture_output=True, text=True, timeout=45)
    return check_result(args, bundle, output, status, stage, reason)


def interrupt(args, bundle):
    command = (args.runner, "validate-submission", bundle, "--image", args.image)
    with subprocess.Popen(
        command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
    ) as child:
        try:
            deadline = time.monotonic() + 4
            while not (active := containers(active=True)):
                assert child.poll() is None and time.monotonic() < deadline
                time.sleep(0.05)
            assert len(active) == 1, active
            info = json.loads(
                subprocess.check_output(
                    (*DOCKER, "container", "inspect", active[0]), text=True, timeout=10
                )
            )[0]
            host = info["HostConfig"]
            assert (host["Runtime"], host["NetworkMode"], host["ReadonlyRootfs"]) == (
                "runsc",
                "none",
                True,
            ), host
            assert (
                host["Memory"],
                host["MemorySwap"],
                host["NanoCpus"],
                host["PidsLimit"],
            ) == (512 * 1024**2, 512 * 1024**2, 10**9, 32), host
            submission = next(
                mount
                for mount in info["Mounts"]
                if mount["Destination"] == "/submission"
            )
            assert not submission["RW"], submission
            child.terminate()
            stdout, stderr = child.communicate(timeout=20)
        finally:
            if child.poll() is None:
                child.kill()
    output = subprocess.CompletedProcess(command, child.returncode, stdout, stderr)
    check_result(args, bundle, output, "worker_error", "protocol", "interrupted")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", required=True, type=Path)
    parser.add_argument("--image", required=True)
    parser.add_argument("python", type=Path)
    parser.add_argument("cpp", type=Path)
    args = parser.parse_args()
    assert not containers(), (
        "Use a dedicated test worker with no active validation jobs."
    )
    validate(args, args.python, "passed", "trial")
    validate(args, args.cpp, "passed", "trial")
    with tempfile.TemporaryDirectory() as directory:
        directory = Path(directory)

        def fixture(name, body, entrypoint="bot.py"):
            return make_zip(directory, name, body, entrypoint)

        bundle = fixture("invalid", BOT, "../bot.py")
        report = validate(args, bundle, "rejected", "package", "invalid_bundle")
        assert "unsafe bundle path" in report["detail"], report
        bundle = fixture("clean-room", CLEAN_ROOM + BOT)
        validate(args, bundle, "passed", "trial")
        bundle = fixture(
            "malformed",
            BOT.replace(
                "        legal =", '        print("bad", flush=True)\n        legal ='
            ),
        )
        validate(args, bundle, "rejected", "protocol", "malformed_reply")
        bundle = fixture(
            "timeout",
            BOT.replace("        legal =", "        time.sleep(1)\n        legal ="),
        )
        validate(args, bundle, "rejected", "protocol", "decision_timeout")
        bundle = fixture(
            "crash",
            'import sys\nprint("fixture crash", file=sys.stderr, flush=True)\nsys.exit(3)\n',
        )
        report = validate(args, bundle, "rejected", "protocol", "bot_exited")
        assert "fixture crash" in report["stderr_tail"], report
        stderr_flood = """
        if message["context"]["hand"] > 2:
            for _ in range(20):
                sys.stderr.write("x" * 65536)
                sys.stderr.flush()
"""
        bundle = fixture(
            "output-cap",
            BOT.replace("        legal =", stderr_flood + "        legal ="),
        )
        validate(args, bundle, "rejected", "trial", "output_limit")
        memory_probe = """
chunks = []
for _ in range(9):
    chunk = bytearray(64 * 1024**2)
    chunk[::4096] = b"x" * (len(chunk) // 4096)
    chunks.append(chunk)
"""
        bundle = fixture("memory-cap", memory_probe + BOT)
        validate(args, bundle, "rejected", "protocol", ("memory_limit", "bot_exited"))
        late_action = """        if message["context"]["hand"] == 100:
            send({"type": "action", "request_id": message["request_id"], "action": {"kind": "bet_to", "amount": 1}})
            continue
"""
        bundle = fixture(
            "hand-100", BOT.replace("        legal =", late_action + "        legal =")
        )
        report = validate(args, bundle, "rejected", "trial", "illegal_action")
        assert report["fault"]["hand"] == 100 and report["fault"]["street"] == "flop", (
            report
        )
        interrupt(args, fixture("interrupt", "import time\ntime.sleep(60)\n"))
    print("Isolated submission validation passed.")


if __name__ == "__main__":
    main()
