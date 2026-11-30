# Entrant quickstart

## 1. Open a terminal

Choose one way to start. The same bot commands work in each terminal.

| Where you work | Quickest setup |
| --- | --- |
| Any device with a browser | [Open in GitHub Codespaces](https://codespaces.new/Mathbookair/Berkeley_Pokerbots_Tic-Tac-Toe?quickstart=1). Sign in to GitHub, create the codespace, and use its terminal once the container is ready. |
| Windows, macOS, or Linux with Docker | [Open the entrant container](#docker). It already has Git, Rust, Python 3.12, and the C++ tools. Docker Desktop supplies the Linux environment on Windows and Mac. |
| macOS with Python | [Install Git, Rust, and Python directly](#macos-python). Use the container or Linux CI for C++ and other native bots. |
| Windows with WSL2 or Ubuntu Linux | [Install the local tools](#ubuntu-and-wsl2). On Windows, use the Ubuntu terminal for the rest of this guide. |
| Other Linux distributions | Install Git, stable Rust, and Python 3.12 using your distribution’s tools, or use Docker. Native bots target Linux x86-64. |

## 2. Run your first match

From the repository root, run the Python starter. The first run builds the runner, checks the bot, and plays 100 hands against five built-in opponents.

```bash
cargo run --locked -p runner -- practice starters/python
```

Pick a starter to make your own bot.

| Starter | Copy and edit | Build step |
| --- | --- | --- |
| Python | Run `cp -R starters/python my-bot`, then edit `act(context, legal)` in `my-bot/bot.py`. Keep `pokerbots_sdk.py` beside it. | Python runs the source directly. |
| C++ | Run `cp -R starters/cpp my-bot`, then edit `act` in `my-bot/bot.cpp`. | Run `sh my-bot/build.sh` on Linux x86-64 or in the entrant container after each edit. |

Practice your version with `cargo run --locked -p runner -- practice my-bot`. Look for **zero substitutions**. BB/100 shows the result against the practice opponents. See the [game rules](rules.md) and [bot protocol](bot-protocol.md) for action formats and timing.

## 3. Prepare the file to submit

```bash
cargo run --locked -p runner -- prepare my-bot --output submission.zip
```

The command packages the folder, practices the exact ZIP for 100 hands, and saves it if the local run passes. It preserves any existing output, so use a new ZIP name for a new version. Your bot folder should contain a root `bot.toml`, its entrypoint, and its supporting files. Keep ZIPs, logs, credentials, and unrelated files outside the bot folder.

In Codespaces, find `submission.zip` in the editor’s file explorer, right-click it, and choose **Download**. In Ubuntu under WSL2, run `explorer.exe .` from the repository folder to open the ZIP’s location in Windows.

Open the [submission page](https://mathbookair.github.io/Berkeley_Pokerbots_Tic-Tac-Toe/#submit) when official submissions are open. Upload the ZIP through the private portal, wait for validation, and activate the passing version you want entered. If the page says submissions are closed, keep the ZIP locally. The browser ZIP check reads package metadata on your device. The hosted validator runs the bot in its own sandbox.

## Troubleshoot a bot

| What you see | What to do |
| --- | --- |
| Missing `bot.toml` or entrypoint | Point the command at `my-bot`, and confirm the manifest and entrypoint match. For the C++ starter, the entrypoint is the compiled `bot` file. |
| Malformed reply or timeout | Run `cargo run --locked -p runner -- check my-bot` for the handshake and scripted decisions. Keep debug output on stderr. Each action has 100 ms including I/O. |
| Substituted decisions during practice | Run `cargo run --locked -p runner -- practice my-bot --hand-log hands.jsonl`. Match the reported hand, street, and action to the public JSON Lines log. Use a new log filename for each run. |
| A strategy takes time to learn | Add `--hands-per-block 1000` to `practice` to use an official-length block. Add `--blocks 2` to test what happens when the process restarts at rotation. |
| You already have a ZIP | Run `cargo run --locked -p runner -- practice submission.zip` to test it. The original `package` command is also available for a ZIP without a practice run. |

The hand log includes public actions, boards, payouts, and substitutions. Use the local runner for bot code you trust.

## Docker

Install and start [Docker Desktop](https://www.docker.com/products/docker-desktop/) on Windows or macOS, or use Docker with Compose on Linux. [Download the repository ZIP](https://github.com/Mathbookair/Berkeley_Pokerbots_Tic-Tac-Toe/archive/refs/heads/main.zip) and extract it, or clone the repo using Git. Open the extracted repository folder that contains `Cargo.toml`.

- **VS Code** with the [Dev Containers extension](https://marketplace.visualstudio.com/items?itemName=ms-vscode-remote.remote-containers). Run **Dev Containers: Reopen in Container** from the Command Palette, then open a new terminal.
- **Docker terminal** from the repository folder. Run the command below. Docker builds the image on first use. The terminal opens in `/workspace`, and your source and submission ZIPs stay in the repository folder on your computer.

```bash
docker compose run --build --rm entrant
```

The container targets Linux x86-64. On Apple Silicon it can run under emulation. Use an x86-64 Linux machine or CI for reliable timing.

## macOS Python

Install [Homebrew](https://brew.sh/), then run these commands in Terminal. The `export` line makes the Python 3.12 command available as `python3` in the current shell.

```bash
brew install git rust python@3.12
export PATH="$(brew --prefix python@3.12)/libexec/bin:$PATH"
git clone https://github.com/Mathbookair/Berkeley_Pokerbots_Tic-Tac-Toe.git
cd Berkeley_Pokerbots_Tic-Tac-Toe
```

For another Terminal session, repeat the `export` line or add it to your shell startup file.

## Ubuntu and WSL2

On Windows, open PowerShell as administrator. Install Ubuntu 24.04, restart if Windows prompts you, and launch **Ubuntu 24.04** from the Start menu to finish creating your Linux user.

```powershell
wsl --install -d Ubuntu-24.04
```

Run the commands below in Ubuntu, either under WSL2 or on Linux. They install Git, Python 3.12, the C++ build tools, and stable Rust.

```bash
sudo apt update
sudo apt install -y git curl ca-certificates python3 build-essential
curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/pokerbots-rustup.sh
sh /tmp/pokerbots-rustup.sh -y --profile minimal
. "$HOME/.cargo/env"
cd ~
git clone https://github.com/Mathbookair/Berkeley_Pokerbots_Tic-Tac-Toe.git
cd Berkeley_Pokerbots_Tic-Tac-Toe
```

Under WSL2, keeping the checkout in your Ubuntu home directory helps builds and bot startup avoid cross-filesystem overhead.
