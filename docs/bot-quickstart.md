# Build and test a poker bot

Start with [Python](../starters/python/) or [C++](../starters/cpp/). Your strategy receives four private cards, a nine-cell grid, and the legal actions. See the [game rules](rules.md) and [bot protocol](bot-protocol.md) for the full contract.

## First practice match

Use stable Rust and Python 3. Build the runner and try the included bot from the repository root.

```bash
cargo build --locked -p runner
target/debug/pokerbots practice starters/python
```

The command checks the bot and plays 120 hands against five built-in opponents. The scoreboard shows BB/100 and substituted decisions. For a longer match, pass `--blocks 5`. Use `--seed 123` to try a different deal. For a larger roster, `simulate --jobs 4` can play up to four independent tables at once.

The GitHub CI artifact named `pokerbots-local-starters` includes an Ubuntu-built Linux x86-64 runner and both tested ZIPs for repository collaborators.

## Change the strategy

Copy the Python starter into a dedicated working folder. Edit `act(context, legal)` in `bot.py` and keep `pokerbots_sdk.py` beside it. The included strategy checks or calls. You can also [build the C++ starter](../starters/cpp/build.sh) on Linux x86-64 using a C++17 compiler, curl, and static C++ libraries.

```bash
sh starters/cpp/build.sh
target/debug/pokerbots practice starters/cpp
```

## Debug a practice run

```bash
target/debug/pokerbots practice my-bot --hand-log hands.jsonl
```

The log records public actions, boards, payouts, and substitutions. Each substitution points to its action number inside that hand. It excludes private cards and seeds. Use stderr for debug prints from your own bot. Practice reports the first bot fault and a limited stderr tail. Pick a new hand-log filename for each run. Ctrl+C stops the local run and terminates active bot processes.

For a quicker diagnostic, `pokerbots check my-bot` checks the bundle, readiness handshake, and scripted decisions on all three streets. The local CLI executes bot code with your own account privileges, so use it for code you trust.

## Create the submission ZIP

A dedicated bot folder should contain `bot.toml`, the entrypoint, and the files the bot needs. The packager includes the folder's contents. Keep unrelated files and previous ZIPs outside it.

```bash
target/debug/pokerbots package my-bot --output submission.zip
target/debug/pokerbots practice submission.zip
```

The package command refuses to overwrite an existing ZIP. Practice the exact ZIP you plan to submit. The future competition portal will accept the same format.
