# Berkeley Pokerbots Tic Tac Toe

Build a bot for six-handed no-limit poker on a 3 × 3 board. Each player gets four private cards and makes a hand using exactly two of them and one full row, column, or diagonal.

**New entrant?** Start with the [quickstart](docs/bot-quickstart.md) for Codespaces, Docker, Windows, macOS, and Ubuntu. The [participant site](https://mathbookair.github.io/Berkeley_Pokerbots_Tic-Tac-Toe/) has an interactive rule guide, Python and C++ downloads, and a browser-local package check.

## Practice and prepare a bot

From the repository root, try the Python starter. Once your own bot is in `my-bot`, use `prepare` to build and practice its submission ZIP in one command.

```bash
cargo run --locked -p runner -- practice starters/python
cargo run --locked -p runner -- prepare my-bot --output submission.zip
```

Official submission status appears on the [participant site](https://mathbookair.github.io/Berkeley_Pokerbots_Tic-Tac-Toe/#submit). The rest of the entrant workflow is in the [quickstart](docs/bot-quickstart.md).

## Run the engine locally

```bash
cargo test --workspace --locked
cargo run --locked -p runner --bin pokerbots -- simulate \
  --bot raise --bot call --bot fold --bot raise --bot call --bot fold \
  --bot raise --bot call --bot fold --bot raise --bot call --bot fold \
  --blocks 2 --seed 42
```

This 12-entrant match plays 4,000 table hands. Each entrant plays 2,000 hands across two blocks. The simulator rotates byes in complete cycles when the field does not fill every seat.

## Project documentation

- [Rulebook](docs/rules.md) and [bot protocol](docs/bot-protocol.md)
- [Platform architecture and planned tournament workflow](docs/architecture.md)
- [Staff validation worker](docs/submission-worker.md) and [GitHub Pages setup](docs/github-pages.md)
- [Performance measurements and host sizing](docs/audit-and-benchmarks.md)
