# Build and test a poker bot

Choose [Python](../starters/python/) or [C++](../starters/cpp/). Either way, the strategy receives your four private cards, the revealed board, and the legal actions. See the [game rules](rules.md) and [bot protocol](bot-protocol.md) for all fields and action types.

The GitHub CI artifact named `pokerbots-local-starters` contains a Linux x86-64 runner and both tested ZIPs for repository collaborators.

## Python

Use Python 3 and stable Rust. Copy the Python starter to a working folder. Edit `act(context, legal)` in `bot.py`. Keep `pokerbots_sdk.py` alongside it. The starter checks when it can and calls when facing a bet. Use stderr for debug output.

From the repository root, build the runner and try the bundled example.

```bash
cargo build --locked -p runner
target/debug/pokerbots check starters/python
target/debug/pokerbots simulate --bot bundle:starters/python \
  --bot call --bot raise --bot fold --bot call --bot fold \
  --blocks 1 --seed 42 --hand-log hands.jsonl
```

The match plays 120 hands. The scoreboard includes each entrant's BB/100 and substituted decisions. `hands.jsonl` contains public actions, board cards, and payouts. Pick a new file each time.

## C++

Build the native starter on Linux x86-64 with a C++17 compiler, curl, and static C++ libraries. The script fetches and verifies the pinned JSON header, then builds a self-contained executable.

```bash
sh starters/cpp/build.sh
target/debug/pokerbots check starters/cpp
target/debug/pokerbots simulate --bot bundle:starters/cpp \
  --bot call --bot raise --bot fold --bot call --bot fold --blocks 1 --seed 42
```

Edit `act` in `bot.cpp` to change the strategy. To use another compiled language, implement the same [protocol](bot-protocol.md) and set the manifest runtime to `native`.

## Package the bot

Place `bot.toml` at the archive root. Include the declared entrypoint and the files it needs. Run from the starter or working folder.

```bash
# Python
python3 -m zipfile -c bot.zip bot.toml bot.py pokerbots_sdk.py

# C++
python3 -m zipfile -c bot.zip bot.toml bot LICENSE-nlohmann.txt
```

Run `pokerbots check path/to/bot.zip` on that exact archive. You can also pass `--bot bundle:path/to/bot.zip` to `simulate`. Checks exercise the handshake and decisions on all three streets. The CLI runs local bot code with your account's privileges. Use it for code you trust. Hosted isolation will be part of the submission service.
