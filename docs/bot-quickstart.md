# Build and test a poker bot

Start with [Python](../starters/python/) or [C++](../starters/cpp/). Your strategy receives four private cards, a nine-cell grid, and the legal actions. See the [game rules](rules.md) and [bot protocol](bot-protocol.md) for the full contract.

## Set up your computer

- **Windows on x86-64.** Install Ubuntu 24.04 under WSL2. In Ubuntu, install stable Rust, Python 3.12, and `build-essential curl`. Clone the repo under your Linux home directory, for example `~/pokerbots`. Run the commands below in the Ubuntu terminal for both Python and C++.
- **macOS on Apple Silicon or Intel.** Install stable Rust and Python 3.12 to develop a Python bot directly in Terminal. For C++ or another native language, build and test inside an Ubuntu amd64 container or on Linux x86-64 CI. The bot you submit is a Linux executable.
- **Linux x86-64.** Install stable Rust and Python 3.12. Install a C++17 compiler and curl if you use the C++ starter.

## First practice match

Use stable Rust and Python 3. Build the runner and try the included bot from the repository root.

```bash
cargo build --locked -p runner
target/debug/pokerbots practice starters/python
```

The command checks the bot and plays 100 hands against five built-in opponents, the same hand count as the submission trial. The scoreboard shows BB/100 and substituted decisions. To test opponent modeling over a full tournament block, pass `--hands-per-block 1000`. Use `--blocks 2` to test a process restart after rotation. Use `--seed 123` to try a different deal. For a larger roster, `simulate --jobs 4` can play up to four independent tables at once.

The GitHub CI artifact named `pokerbots-local-starters` includes an Ubuntu-built Linux x86-64 runner and both tested ZIPs for repository collaborators.

## Change the strategy

Copy the Python starter into a dedicated working folder. Edit `act(context, legal)` in `bot.py` and keep `pokerbots_sdk.py` beside it. The included strategy checks or calls. You can also [build the C++ starter](../starters/cpp/build.sh) on Linux x86-64 using a C++17 compiler, curl, and static C++ libraries.

```bash
sh starters/cpp/build.sh
target/debug/pokerbots practice starters/cpp
```

On a Mac, you can build and practice the C++ starter with Docker Desktop. From the repository root, start an amd64 Ubuntu container and keep its build output inside the container.

```bash
docker run --rm -it --platform linux/amd64 \
  --mount "type=bind,source=$PWD,target=/source,readonly" ubuntu:24.04 bash
```

In that shell, run the commands below. On Apple Silicon, use amd64 Linux CI when you need to measure bot response time.

```bash
apt-get update
apt-get install -y --no-install-recommends build-essential ca-certificates curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh
sh /tmp/rustup.sh -y
. "$HOME/.cargo/env"
mkdir /work
tar -C /source --exclude=.git --exclude=target -cf - . | tar -C /work -xf -
cd /work
sh starters/cpp/build.sh
cargo run --locked -p runner -- practice starters/cpp
```

To keep a ZIP built in the container, also mount a dedicated host output directory with `--mount "type=bind,source=$PWD/submissions,target=/output"` (create it before starting the container) and run `target/debug/pokerbots package starters/cpp --output /output/submission.zip`. On amd64 Linux CI, run the same build, practice, and package commands on the CI host and save the ZIP as an artifact.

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
