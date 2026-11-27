"""Small standard-library client for Berkeley Pokerbots JSON Lines version 1."""

import json
import sys

PROTOCOL_VERSION = 1


def _send(message):
    print(json.dumps(message, separators=(",", ":")), flush=True)


def run(act, on_result=None):
    """Call act(context, legal) for each decision and optionally handle hand results."""
    hello = sys.stdin.readline()
    if not hello:
        return
    message = json.loads(hello)
    if (
        message.get("type") != "hello"
        or message.get("protocol_version") != PROTOCOL_VERSION
    ):
        raise ValueError("expected hello with protocol_version 1")
    _send({"type": "ready", "protocol_version": PROTOCOL_VERSION})

    for line in sys.stdin:
        message = json.loads(line)
        kind = message["type"]
        if kind == "request_action":
            _send(
                {
                    "type": "action",
                    "request_id": message["request_id"],
                    "action": act(message["context"], message["legal"]),
                }
            )
        elif kind == "hand_result" and on_result is not None:
            on_result(message)
        elif kind == "goodbye":
            return
