# Code audit and runtime estimates

## Audit changes

- Updated the locked ZIP parser, Tokio, Bytes, and Rustix after the original Cargo.lock produced seven RustSec advisories and two unsoundness warnings. The updated lockfile passed the same scan with zero advisories and warnings. CI checks the lockfile for advisories and fails on unsound or yanked dependencies.
- ZIP validation now checks local and central headers for consistency, rejects overlap and duplicate names, and retains the archive size, expanded size, and path checks.
- The five-card evaluator uses a fixed-size rank buffer. The exhaustive test covers all 2,598,960 distinct five-card hands and checks the category distribution and 7,462 rank classes. A randomized hand test also exercises legality, termination, and chip conservation.
- Table bots now complete readiness and shutdown concurrently. A clean shutdown can finish when the bot closes stdout. The runner still signals its process group before reaping it on Unix.
- `pokerbots practice` checks a bot and plays it against five opponents. `package` creates a ZIP without replacing an existing file. Public hand logs identify the exact action replaced when a bot fails to respond. CI checks Rust, Python, and C++ formatting and runs the participant workflow on both starter languages.

## Matched local measurements

Release builds were run on Linux x86-64 with an AMD EPYC 9V74 and a two-CPU cgroup quota. Built-ins played 120,000 table hands. External profiles played 7,200 table hands each. All used one independent table runner, seed 42, and logging off. These are starter strategies with minimal thinking time.

| Profile | Before, table hands/s | After, table hands/s |
|---|---:|---:|
| Six built-in call bots | 55,593 | 67,739 |
| Two Python, one native, three built-in bots | 423 | 1,112 |
| Six Python starter bots | 229 | 627 |
| Six native starter bots | 261 | 715 |
| Five Python and one native starter | — | 773 |

## Planning for an i9-12900K with 32 GB RAM

This program uses the CPU to run the engine and the bots. The RTX 5070 Ti does not participate in these measurements.

A table hand includes everyone at one table. At least two million table hands must be completed across the event. The target for a 48-hour finish is **11.6 table hands/s** before operational headroom. Use **18 table hands/s** as the rehearsal target.

To show how bot compute affects the schedule, the table below models five Python check/call bots taking 15 Python decisions per table hand. It adds the measured 1.29 ms starter overhead per hand and divides the work evenly across four or eight concurrent tables. These are compute scenarios for planning. Measure sustained throughput on the target machine with the deployed runtime, turn deadlines, and real bots.

| Average extra time per Python decision | Four tables | Eight tables |
|---|---:|---:|
| 1 ms | 2.3 h | 1.1 h |
| 5 ms | 10.6 h | 5.3 h |
| 10 ms | 21.0 h | 10.5 h |
| 25 ms | 52.3 h | 26.1 h |

Aggressive bots can add decisions per hand. CPU and memory contention, sandbox startup, and logging also affect the wall time. This estimate assumes one native bot per table with starter-like decision time. In the preliminary mostly-Python profile on the audit machine, two local workers did not give a twofold speedup.

## Rehearse on the competition host

1. Use Linux x86-64, stable Rust, Python 3, and a C++17 toolchain if building the native starter. The benchmark runs only known local bots. The hosted service and isolation still need deployment and a separate rehearsal.
2. Start the rehearsal at four concurrent tables. The planned 512 MiB cap is 12 GiB of bot memory across four tables and 24 GiB across eight. Check CPU saturation, peak memory, I/O, timeouts, and substitutions before increasing concurrency.
3. Run a representative field through the actual worker and storage setup. Budget for a backup and enough disk for the chosen hand log policy. Use completed table hands divided by elapsed wall time to size the event.
4. In GitHub, make the `test` and `dependency-audit` checks required on `main` if you want failed checks to block merges.

```bash
cargo build --release --locked -p runner
sh starters/cpp/build.sh
python3 scripts/benchmark.py --profile mostly-python --hands 120000 --workers 4
```

The benchmark script uses independent six-seat local matches to measure aggregate throughput. It does not produce official scores or exercise the future hosted scheduler. It validates complete hands and chip conservation per run and reports any substituted decisions.
