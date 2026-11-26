# Berkeley Pokerbots Tic Tac Toe

The competition is open to registered teams. Teams have three weeks to build and validate a bot. After the deadline, the platform freezes one active bot per team, simulates at least two million table hands, and ranks teams by net big blinds per 100 hands.

## Tic Tac Toe poker rules

- Seat two to six players using a standard 52-card deck. Reset each stack to 100 BB at the start of every hand. Each player posts a 2 BB ante and receives four private cards. Use 100 chips per BB, with no blind posts or preflop betting.
- Reveal the four edge-center cards on the flop, the four corners on the turn, and the center card on the river. Hold a no-limit betting round after each reveal. The first eligible seat clockwise from the button acts first. Rotate the button each hand.
- The minimum opening bet is 1 BB. A full raise must increase the bet by at least the last full raise increment. Short all-ins are legal and reopen action for an already-acted player once the total increase that player faces reaches a full raise. Return uncalled chips, settle side pots independently, and award odd chips clockwise from the button.
- At showdown, score the best standard high hand made from exactly two private cards and exactly three board cards on one row, column, or diagonal. There are 48 candidate hands. When everyone but one player folds, award the pot immediately. If further betting is impossible, reveal the remaining board and settle the pots.

## Repository and architecture

```text
crates/poker-core/     Pure poker rules, evaluator, and settlement
crates/bot-protocol/   Versioned JSON Lines messages and schemas
crates/runner/         Bot lifecycle, table sessions, and local CLI
crates/competition/    Axum API, workers, scheduling, and scoring
starters/             Python SDK, native Linux starter, reference bots
web/                  Participant portal
fixtures/             Rules, protocol, and scoring test cases
docs/                 Rulebook, quickstart, architecture, and staff runbook
deploy/               Local and hosted configuration
.github/workflows/    CI and release builds
```

Use Rust for the engine, runner, and Axum service. Keep game rules independent of clocks and I/O. Serve the small TypeScript frontend from the same origin as the API. PostgreSQL stores contest state and jobs. Private S3-compatible storage holds uploads and result artifacts.

A bot reads JSON Lines on stdin, writes replies on stdout, and sends diagnostics to stderr. The protocol includes `hello` / `ready`, `request_action` / `action`, `hand_result`, and `goodbye`. Each request supplies a request ID, deadline, the bot’s four cards, the nine board cells in row-major order, public stacks and hand history, and legal actions with bet-to and raise-to bounds. Use `null` for unrevealed cells. Keep deck seeds and opponents’ unrevealed cards inside the engine.

Run hosted bots under gVisor on dedicated Linux workers. Use pinned runtime images, unprivileged execution, disabled networking, read-only submission mounts, and bounded writable space and output. Start with 512 MiB, one vCPU, a five-second ready handshake, and 100 ms per decision. Validate these settings before registration opens and publish them for all entrants. Substitute check when legal and fold otherwise for illegal, malformed, or timed-out decisions. A bot-attributable crash uses that fallback for the remainder of the session. A worker fault triggers a retry.

## Bot creation and submission

1. Download a starter and prebuilt CLI from GitHub Releases. The Python starter exposes `act(context, legal)`. The native starter documents a reproducible Linux x86-64 build.
2. Run `pokerbots check` for protocol fixtures and `pokerbots simulate` for local matches against reference bots. Simulations produce BB/100 and a local hand history.
3. Upload a ZIP privately through the contest site after verifying an email address. Support one team membership per participant. Include a root `bot.toml` with `protocol_version`, `runtime`, and `entrypoint`. Launch profiles support Python with the standard library or vendored pure-Python dependencies and prebuilt native Linux x86-64 executables.
4. The upload API returns `202` and a submission ID. Show the packaging, protocol, and trial stages with a short reason and bounded diagnostics on failure. Teams can revise uploads and explicitly activate any passing version during the build window. Hosted practice is limited to validation.
5. At the cutoff, atomically freeze one active, validated version per team. Record the artifact, engine, and runtime image digests and the rules version. Pending or inactive entries are ineligible. Publish the opening time, cutoff, scoring rules, and prizes before registration.

GitHub hosts source, rules, releases, and an optional participant workflow that creates a ZIP after local-equivalent checks. The contest portal owns registration, uploads, activation, and results. Participants may develop in a private repo or locally.

## Official run and scoring

Shuffle the entire field independently each round and partition it into balanced tables of up to six. Each team appears once per round. Play 120 hands per table session with one process per entrant for that session. Run complete rounds until the schedule includes at least two million table hands. Every team plays the same number of hands, with a complete button rotation in each session.

Persist each session’s roster, digests, and private deal seed. Derive deal and seating randomness separately. Use renewable leases and accept results only from the current attempt. Retry worker failures using the same roster and deal seed. Require exactly one committed result per session before publication.

Compute `BB/100 = 100 × net chips ÷ (chips per BB × hands played)`, including antes in net chips. Rank by exact totals before rounding the display. Equal scores share a rank. Publish final hand counts and scores and provide staff a CSV for prize administration. Keep raw submissions, private cards, and seeds in staff-only storage.

## Delivery and verification

Build the rules engine and local CLI first, followed by the starters, hosted submission portal, and official scheduler and scorer. Test exact-card selection, reveal order, river betting, all-in behavior, side pots, and chip conservation. Exercise both submission profiles from a fresh machine and test activation at the cutoff. Kill a worker during a match and verify one result is committed after retry.

Run a full staff rehearsal on the hosted workers before registration, including a representative mix of runtimes and slow bots. Target at least 18 table hands per second for a nominal 48-hour final. Monitor queue age, completed hands, retries, bot faults, and storage usage.
