"""Edit act to change how your bot plays."""

from pokerbots_sdk import run


def act(context, legal):
    """Check whenever legal. Call when facing a bet."""
    return {"kind": "check" if legal["can_check"] else "call"}


if __name__ == "__main__":
    run(act)
