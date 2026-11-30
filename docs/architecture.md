# Platform architecture

## Available components

| Path | Responsibility |
| --- | --- |
| `crates/poker-core/` | Poker rules, hand evaluation, and settlement without clock or I/O dependencies. |
| `crates/bot-protocol/` | JSON Lines v1 messages and test fixtures. |
| `crates/runner/` | Bot process lifecycle, local practice, tournament simulation, and staff submission validation. |
| `starters/` | Python SDK and C++ source starter. |
| `web/` | Public GitHub Pages site. It serves rules and starter downloads and reads package metadata in the browser. |
| `deploy/submission-worker/` | Linux gVisor runtime image and host cleanup timer. |
| `.devcontainer/` and `compose.yaml` | Entrant development environment for Docker and Codespaces. |

The staff worker checks the exact ZIP before it plays a 100-hand validation trial in gVisor. It uses a pinned image, one vCPU, 512 MiB RAM, no network, a five-second handshake, and 100 ms per decision. See the [staff runbook](submission-worker.md) for the full limits, report format, and worker setup.

## Planned private submission flow

1. The organizer publishes the registration window, cutoff, scoring rules, and prizes. The proposed build window is three weeks.
2. Teams verify an email address and submit a ZIP through the private portal. The API returns `202` and a submission ID. A dedicated worker runs package, protocol, and trial checks, then returns a stage and bounded diagnostics.
3. Teams may revise a submission and activate one passing version before the cutoff. At the cutoff the service atomically freezes one active, validated ZIP per team with its artifact, engine, and runtime image digests and rules version.
4. The portal keeps submission artifacts and diagnostics private. GitHub Pages links to this service once its HTTPS URL is configured. The planned host uses a Rust Axum API, PostgreSQL for contest state and jobs, and private S3-compatible artifact storage.

## Official tournament

Seat six entrants per table and reshuffle after each 1,000-hand block. Use `simulate --min-table-hands 2000000` to run until the first complete bye cycle with at least two million table hands. The planned hosted scheduler keeps one process per entrant for a table block. The [rulebook](rules.md) describes equal playing time and ranking by exact BB/100 before display rounding.

Persist each table block’s roster, artifact digests, and private deal seed. Use separate seating and deal randomness, renewable leases, and a single committed result per block. On worker failure retry the same roster and seed. During a hosted match, use check or fold for invalid or late actions. Use that fallback for the rest of a block after a bot-attributable crash.

Publish final hand counts and scores and give staff a CSV for prize administration. Keep submissions, private cards, and deal seeds in staff-only storage. Before opening registration, rehearse both bot profiles, submission activation and cutoff, equal bye counts, and worker recovery. Track queue age, hands completed, retries, bot faults, and storage usage. See the [performance notes](audit-and-benchmarks.md) for timing and concurrency targets.
