# Staff submission validation

Run the validator on a dedicated Ubuntu 24.04 Linux x86-64 worker with Docker, cgroup v2 CPU, memory, swap and PID controls, and gVisor configured as the Docker runtime named `runsc`. The staff account needs access to the local Docker socket. Only trusted staff and automation should have access to that account or socket. Keep Docker and gVisor patched. Configure gVisor with `--network=none` and `--gvisor-marker-file=true`; keep cgroup enforcement enabled.

## Set up and verify

Build a Linux amd64 worker image and record its immutable image ID. The image supplies Ubuntu 24.04 glibc 2.39, libstdc++ from Ubuntu 24.04, and Python 3.12. Prefer statically linked x86-64 binaries for portability across local and hosted testing.

```bash
docker build --pull --iidfile /tmp/pokerbots-image-id deploy/submission-worker
cargo build --release --locked -p runner
sh starters/cpp/build.sh
target/release/pokerbots package starters/python --output /tmp/pokerbots-python.zip
target/release/pokerbots package starters/cpp --output /tmp/pokerbots-cpp.zip

export POKERBOTS_VALIDATION_SEED="$(python3 -c 'import secrets; print(secrets.randbits(64))')"
python3 scripts/test-submission-worker.py \
  --runner "$PWD/target/release/pokerbots" \
  --image "$(cat /tmp/pokerbots-image-id)" \
  /tmp/pokerbots-python.zip /tmp/pokerbots-cpp.zip
```

Run these checks on the intended worker before accepting participant ZIPs and after changing the kernel, Docker, gVisor, or runtime image. Keep the staff-controlled seed in the worker configuration and use the same value when retrying a validation. The seed applies to the trial only.

Install the independent cleanup timer before taking uploads.

```bash
sudo install -D -m 0644 deploy/submission-worker/reap.py /usr/local/libexec/pokerbots-reap.py
sudo install -m 0644 deploy/submission-worker/pokerbots-reap.service \
  deploy/submission-worker/pokerbots-reap.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now pokerbots-reap.timer
systemctl list-timers pokerbots-reap.timer
```

The worker stages one job at a time under its private `/var/tmp/pokerbots-submission-worker` directory and removes its containers on completion, cancellation, or a 15-minute job timeout. The timer checks once per minute and removes validation containers older than 15 minutes. Staff can review `journalctl -u pokerbots-reap.service`. After a hard worker crash, check for orphaned job directories when the worker is idle.

## Validate one ZIP

```bash
target/release/pokerbots validate-submission submission.zip --image "$(cat /tmp/pokerbots-image-id)"
```

The worker checks the ZIP, runs scripted protocol checks, then starts a fresh sandbox for 100 hands against five reference bots. A passing bot completes every hand with zero substitutions and exits cleanly. The sandbox uses one vCPU, 512 MiB RAM without swap, 32 processes, a 32 MiB writable `/tmp`, and a read-only bundle. The handshake takes at most five seconds and each decision at most 100 ms, including I/O. Protocol output is limited to 16 MiB total and 1 MiB per line. Stderr is limited to 1 MiB total.

The command writes one JSON object to stdout. Each report includes `status`, `stage` (`package`, `protocol`, or `trial`), `zip_sha256`, and `image_id`. The digest fields may be null if validation stops before they are known. A pass reports `hands_played: 100`. Other results include a stable `reason` code. When available, `detail` explains a package error and `fault` identifies a hand, street, and action. The optional `stderr_tail` contains at most 8 KiB of bot-controlled text. Render it as plain text and restrict access to staff and the submitting team.

| Exit | Status | Staff action |
| --- | --- | --- |
| 0 | `passed` | Record the digest of the accepted ZIP and runtime image. |
| 1 | `rejected` | Share the package or bot fault with the submitting team. |
| 2 | `worker_error` | Retry the same ZIP after resolving the worker error. |

For `docker_unavailable`, `runsc_unavailable`, `unsafe_runsc_configuration`, or `resource_controls_unavailable`, check the daemon, runtime, and host cgroup settings before retrying. For `sandbox_cleanup_failed`, check the daemon and cleanup timer. Worker diagnostics go to stderr separately from the JSON report.
