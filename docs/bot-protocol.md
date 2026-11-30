# Bot protocol version 1

A bot reads UTF-8 JSON Lines from standard input and writes one newline-terminated JSON object per reply to standard output. Flush each reply. Write diagnostics to stderr. A protocol line can contain up to 1 MiB of JSON. See the [sample exchange](../fixtures/protocol/v1.jsonl).

## Process lifecycle

| Direction | Type | Fields and behavior |
|---|---|---|
| Engine → bot | `hello` | `protocol_version` is the integer `1`. `entrant` is a one-based ID for the simulation and `seat` is a zero-based position within the table. |
| Bot → engine | `ready` | Send `{"type":"ready","protocol_version":1}` within five seconds. |
| Engine → bot | `request_action` | Includes `request_id`, `deadline_ms`, `context`, and `legal`. The decision deadline is 100 ms in practice and hosted validation, including I/O. |
| Bot → engine | `action` | Echo the integer `request_id` with one legal `action`. There is one outstanding request per bot. Older replies are discarded. |
| Engine → bot | `hand_result` | Includes `hand`, your signed `net_chips`, and `public` board and settlement details. No reply is expected. |
| Engine → bot | `goodbye` | Exit promptly when you receive this message or when input closes. |

A process lasts one table block. A tournament block is 1,000 hands. Local practice and the hosted submission trial default to 100 hands. You can keep state in memory across hands in that block. The runner stages a fresh working directory and starts a new process each block. In hosted validation the bundle is read-only, networking is disabled, and writable scratch space is limited to 32 MiB under `/tmp`. The local CLI substitutes check or fold for invalid and late actions. After a crash it substitutes actions for the rest of the block. The check command reports the stage and the stderr tail when a bot fails.

## Decision context

- `hand` starts at 1 in each block and increases through the final hand of that block. `seat` and `button` use indices 0 through 5.
- `street` is `flop`, `turn`, or `river`. `hole_cards` contains exactly four card codes such as `As` or `Td`. The nine `board` cells are row-major. Unrevealed cells are `null`.
- `seats` lists six public objects in seat order. Each has `stack`, `committed_street`, `committed_total`, and `status` (`active`, `folded`, or `all_in`).
- `history` records previous actions in the hand, with `street`, `seat`, `action`, and `chips_added`. Antes are included in `committed_total`.
- `legal` contains `can_fold`, `can_check`, `to_call`, and `call_amount`. A positive `call_amount` allows a call and is the amount the player can actually add. `bet_to` and `raise_to` are inclusive `{ "min": ..., "max": ... }` ranges or `null`. `all_in_to` is the legal shove total or `null`.

Reply with an action object whose `kind` is `fold`, `check`, `call`, `bet_to`, `raise_to`, or `all_in`. For a bet or raise, include integer `amount` in chips. The amount is your total contribution on the current street. A short shove uses `all_in`.

```json
{"type":"action","request_id":1,"action":{"kind":"bet_to","amount":100}}
```

`hand_result.public` includes the final visible `board`, `went_to_showdown`, an optional `uncalled` return (`{ "seat": ..., "amount": ... }`), and `pots`. Each pot has its `amount`, `eligible` seats, and `winners` with their amounts. Private cards and seeds are absent from results and hand logs.

## Bundle manifest

```toml
protocol_version = 1
runtime = "python3"
entrypoint = "bot.py"
```

Python 3.12 bots can use the standard library and bundle any pure-Python dependencies they need. Use `runtime = "native"` for a Linux x86-64 executable. Include everything the bot needs to run from the bundle using the [starter workflow](bot-quickstart.md). The entrypoint is a regular file addressed by a bundle-relative path with forward slashes. ZIPs can use stored or deflate compression. Upload preparation and runtime checks use a 25 MiB ZIP limit, a 100 MiB expanded limit, and a 4,096-entry limit. Archives with conflicting file headers, overlapping entries, duplicate paths, symlinks, or paths outside the bundle are rejected.
