# Code audit and runtime estimates

## Audit changes

- Updated the locked ZIP parser, Tokio, Bytes, and Rustix after the original Cargo.lock produced seven RustSec advisories and two unsoundness warnings. The updated lockfile passed the same scan with zero advisories and warnings. CI checks the lockfile for advisories and fails on unsound or yanked dependencies.
- ZIP validation now checks local and central headers for consistency, rejects overlap and duplicate names, and retains the archive size, expanded size, and path checks.
- The five-card evaluator uses a fixed-size rank buffer. The exhaustive test covers all 2,598,960 distinct five-card hands and checks the category distribution and 7,462 rank classes. A local comparison confirmed identical encoded rankings for every one of those five-card hands. A randomized hand test also exercises legality, termination, and chip conservation.
- Table bots complete readiness and shutdown concurrently. The local simulator can run independent tables concurrently with `--jobs` and preserves the seeded deal order and log order. A clean shutdown can finish when the bot closes stdout. The runner signals its process group before reaping it on Unix. It also terminates active bots when a local run is interrupted.
- `pokerbots practice` checks a bot and plays it against five opponents. `prepare` creates and practices a submission ZIP without replacing an existing file. Public hand logs identify the exact action replaced when a bot fails to respond. CI checks Rust, Python, and C++ formatting, generates Rust documentation with warnings treated as errors, and runs the participant workflow on both starter languages.

## Matched local measurements

Release builds were run on Linux x86-64 with an AMD EPYC 9V74 and a two-CPU cgroup quota. Built-ins played 120,000 table hands. External profiles played 7,200 table hands each. All used one independent table runner, seed 42, and logging off. These are starter strategies with minimal thinking time. The original measurements used 120-hand table blocks and trusted local execution.

| Profile | Before, table hands/s | After, table hands/s |
|---|---:|---:|
| Six built-in call bots | 55,593 | 67,739 |
| Two Python, one native, three built-in bots | 423 | 1,112 |
| Six Python starter bots | 229 | 627 |
| Six native starter bots | 261 | 715 |
| Five Python and one native starter | — | 773 |

The mostly-Python sustained run used two independent simulator processes on the same two-CPU audit machine. It completed **1,320,000 table hands in 25 min 10 sec**, or about **874 hands/s**. The benchmark validated chip conservation and scoring for every completed batch. The run stopped at that checkpoint. At that observed starter-bot rate, two million hands would take about **38 minutes**. The duration is an extrapolation on the audit machine. Participant bots and the hosted runtime can be slower.

## Planning for the i9-12900K and WSL2

The target is an i9-12900K with 32 GB of RAM, running Linux inside WSL2. The engine and starter bots use the CPU. The RTX 5070 Ti does not participate in these measurements.

A table hand includes everyone at one table. Completing full blocks and bye cycles means the event may play slightly more than two million table hands.

| Entrants | Tables per block | Complete bye cycle | Table hands for the final | Hands per entrant |
|---|---:|---:|---:|---:|
| 30 | 5 | 1 block | 2,000,000 | 400,000 |
| 50 | 8 | 25 blocks | 2,000,000 | 240,000 |

With 1,000-hand blocks the 50-team case rotates two byes per block. To finish two million table hands in 24 hours, sustain **23.2 table hands/s**. Aim for **31 table hands/s** in the rehearsal to leave about 30% rate headroom.

The scenarios below model five Python check/call bots taking about 15 Python decisions per table hand. Each estimate adds the measured 1.29 ms starter overhead per hand. It assumes similar table speeds and accounts for the simulator finishing every table before it reseats the next block. With 30 teams and four slots, the fifth table needs a second wave, so the average is 2.5 active tables. At five slots all five tables can play together.

| Average extra time per Python decision | 30 teams, 4 slots | 30 teams, 5 slots | 50 teams, 4 slots | 50 teams, 8 slots |
|---|---:|---:|---:|---:|
| 1 ms | 3.6 h | 1.8 h | 2.3 h | 1.1 h |
| 5 ms | 17.0 h | 8.5 h | 10.7 h | 5.3 h |
| 10 ms | 33.6 h | 16.8 h | 21.2 h | 10.6 h |
| 25 ms | 83.6 h | 41.8 h | 52.7 h | 26.3 h |

At 30 teams and five active tables, **11–22 hours** is a planning range for bots averaging 5–10 ms of extra work per decision, with a 30% time allowance. A 25 ms average can take longer than a day. The range uses the workload assumption and has not been measured on the i9. Aggressive bots can add decisions per hand. CPU and memory contention, sandbox startup, and logging affect the wall time. The estimate assumes one native bot per table with starter-like decision time. On the audit machine, two local workers did not give a twofold speedup. Measure sustained throughput on the target machine with the deployed runtime, turn deadlines, and real bots.

## Rehearse trusted bots on WSL2

1. Use an Ubuntu WSL2 distribution and clone the repo inside its Linux filesystem, such as `~/pokerbots`. Check the allocated CPUs, RAM, and disk with `nproc`, `free -h`, and `df -h .`. Install stable Rust, Python 3, curl, and a C++17 toolchain.
2. Rehearse four concurrent tables for both field sizes. Try five for 30 teams and six for 50 teams once CPU and memory look stable. The planned 512 MiB limit is 12 GiB across four fully populated tables, 15 GiB across five, and 24 GiB across eight, before WSL, worker, and storage overhead. Keep enough RAM for Windows during the rehearsal.
3. Run representative bots under the actual hosted isolation before opening uploads. Use the [staff submission worker](submission-worker.md) on dedicated Linux and verify its runtime, network, and resource limits there.
4. Estimate log storage separately. Two 600-hand local samples project to about 3 GiB of raw JSONL at two million hands for check/call play and 17 GiB for repeated raising. Official retention needs to account for the actual field, artifacts, and backups.
5. In GitHub, require the `test` and `dependency-audit` checks on `main` if failed checks should block merges.

```bash
cargo build --release --locked -p runner
sh starters/cpp/build.sh
python3 scripts/benchmark.py --profile mostly-python --hands 120000 --entrants 30 --jobs 4
python3 scripts/benchmark.py --profile mostly-python --hands 120000 --entrants 50 --jobs 4
```

The benchmark validates equal hand exposure for entrants and chip conservation. It reports timing and substituted decisions. Use a result with zero substitutions to estimate that workload, then confirm throughput with the event's real bots and log settings. Independent simulator processes can be timed with `--workers`. Pass `--hands-per-block 120` to use the original block length, or use the matching script from the earlier revision when testing an older runner.
