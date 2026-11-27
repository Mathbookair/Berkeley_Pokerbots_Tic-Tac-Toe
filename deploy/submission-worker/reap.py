"""Remove only expired Pokerbots validation containers from the local daemon."""

from datetime import datetime, timedelta, timezone
import json
import subprocess

DOCKER = ("docker", "--host=unix:///var/run/docker.sock")
LABEL = "label=edu.berkeley.pokerbots.validation"
JOB_DEADLINE = timedelta(minutes=15)


def docker(*args, check=True):
    return subprocess.run(
        (*DOCKER, *args), check=check, capture_output=True, text=True, timeout=15
    )


def main():
    ids = docker("container", "ls", "-aq", "--filter", LABEL).stdout.split()
    cutoff = datetime.now(timezone.utc) - JOB_DEADLINE
    for container in ids:
        info = docker(
            "container",
            "inspect",
            "--format",
            "{{json .Created}}",
            container,
            check=False,
        )
        if info.returncode:
            # The worker may have removed it since listing.
            if "No such container" in info.stderr:
                continue
            raise RuntimeError(info.stderr.strip())
        created = datetime.fromisoformat(json.loads(info.stdout))
        if created <= cutoff:
            removed = docker("container", "rm", "--force", container, check=False)
            if removed.returncode and "No such container" not in removed.stderr:
                raise RuntimeError(removed.stderr.strip())
            if not removed.returncode:
                print(f"Removed expired Pokerbots validation container {container}")


if __name__ == "__main__":
    main()
