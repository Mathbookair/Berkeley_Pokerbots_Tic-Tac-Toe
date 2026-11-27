"""Run the fixed worker command without a shell inside the sandbox."""

import os
import sys

try:
    os.execv(sys.argv[1], sys.argv[1:])
except OSError as error:
    sys.exit(f"Could not launch bundle entrypoint ({error.strerror})")
