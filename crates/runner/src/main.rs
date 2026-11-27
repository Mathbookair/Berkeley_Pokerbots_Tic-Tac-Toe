use clap::{Parser, Subcommand, ValueEnum};
use runner::{check_bot, simulate_tables, Bot, Bundle, Score, Strategy};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "pokerbots", about = "Play local six-handed Tic Tac Toe poker")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate a bot folder or ZIP and run scripted checks.
    Check { path: PathBuf },
    /// Package a bot folder as a submission ZIP.
    Package {
        folder: PathBuf,
        #[arg(long, short)]
        output: PathBuf,
    },
    /// Check a bot, then play it against five built-in opponents.
    Practice {
        path: PathBuf,
        /// Number of 120-hand blocks.
        #[arg(long, default_value_t = 1)]
        blocks: u32,
        /// Seed used for repeatable seating and deals.
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Write public actions, substituted decisions, and payouts as JSON Lines.
        #[arg(long)]
        hand_log: Option<PathBuf>,
    },
    /// Run a local match for complete 120-hand table blocks.
    Simulate {
        /// A built-in (fold, call, raise) or bundle:<path>. Repeat at least six times.
        #[arg(long, required = true)]
        bot: Vec<String>,
        /// Number of 120-hand blocks, including any rotating byes.
        #[arg(long)]
        blocks: u32,
        /// Seed used for repeatable seating and deals.
        #[arg(long)]
        seed: u64,
        /// Maximum number of independent tables to run at once.
        #[arg(long, default_value_t = NonZeroUsize::MIN)]
        jobs: NonZeroUsize,
        /// Write public actions, substituted decisions, and payouts as JSON Lines.
        #[arg(long)]
        hand_log: Option<PathBuf>,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run(Cli::parse().command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Check { path } => {
            validate(&load(&path)?).await?;
            println!("passed: bundle, handshake, and scripted flop, turn, and river decisions");
        }
        Command::Package { folder, output } => {
            if !folder.is_dir() {
                return Err(format!("expected a bot folder: {}", folder.display()));
            }
            let bundle = load(&folder)?;
            bundle
                .write_zip(&output)
                .map_err(|error| format!("writing ZIP {}: {error}", output.display()))?;
            println!(
                "Created {}. Run pokerbots check on this ZIP before submitting it.",
                output.display()
            );
        }
        Command::Practice {
            path,
            blocks,
            seed,
            hand_log,
        } => {
            if blocks == 0 {
                return Err("the block count must be positive".into());
            }
            let bundle = load(&path)?;
            validate(&bundle).await?;
            eprintln!("Check passed. Playing {blocks} block(s) against five built-in opponents.");
            let bots = [
                Bot::Bundle(bundle),
                Bot::BuiltIn(Strategy::Call),
                Bot::BuiltIn(Strategy::Raise),
                Bot::BuiltIn(Strategy::Fold),
                Bot::BuiltIn(Strategy::Call),
                Bot::BuiltIn(Strategy::Fold),
            ];
            let scores = play(&bots, blocks, seed, NonZeroUsize::MIN, hand_log).await?;
            print_scores(&scores, true);
            let bot = scores
                .iter()
                .find(|score| score.entrant == 0)
                .expect("practice bot is seated");
            if let Some(fault) = &bot.first_fault {
                eprintln!(
                    "Your bot had {} substituted decision(s).",
                    bot.substitutions
                );
                return Err(format!(
                    "practice encountered a bot fault: {}",
                    fault.lines().next().unwrap_or(fault).escape_debug()
                ));
            }
            eprintln!(
                "Your bot played {} hands at {:.2} BB/100 with zero substitutions.",
                bot.hands,
                bot.bb_per_100()
            );
        }
        Command::Simulate {
            bot,
            blocks,
            seed,
            jobs,
            hand_log,
        } => {
            let bots: Vec<_> = bot
                .iter()
                .map(|spec| {
                    if let Some(path) = spec.strip_prefix("bundle:") {
                        load(Path::new(path)).map(Bot::Bundle)
                    } else {
                        Strategy::from_str(spec, false).map(Bot::BuiltIn)
                    }
                })
                .collect::<Result<_, _>>()?;
            let has_external = bots.iter().any(|bot| matches!(bot, Bot::Bundle(_)));
            let scores = play(&bots, blocks, seed, jobs, hand_log).await?;
            print_scores(&scores, has_external);
        }
    }
    Ok(())
}

async fn validate(bundle: &Bundle) -> Result<(), String> {
    check_bot(bundle).await.map_err(|error| {
        if error.stderr_tail.is_empty() {
            error.to_string()
        } else {
            let tail = error
                .stderr_tail
                .lines()
                .map(|line| line.escape_debug().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            format!("{error}\nbot stderr:\n{tail}")
        }
    })
}

async fn play(
    bots: &[Bot],
    blocks: u32,
    seed: u64,
    jobs: NonZeroUsize,
    hand_log: Option<PathBuf>,
) -> Result<Vec<Score<String>>, String> {
    let mut log = hand_log
        .map(|path| {
            File::create_new(&path)
                .map(BufWriter::new)
                .map_err(|error| format!("opening hand log {}: {error}", path.display()))
        })
        .transpose()?;
    let scores = simulate_tables(
        bots,
        blocks,
        seed,
        jobs,
        log.as_mut().map(|log| log as &mut dyn Write),
    )
    .await
    .map_err(|error| error.to_string())?;
    if let Some(log) = &mut log {
        log.flush()
            .map_err(|error| format!("flushing hand log: {error}"))?;
    }
    Ok(scores)
}

fn print_scores(scores: &[Score<String>], has_external: bool) {
    let extra = if has_external { "\tsubstitutions" } else { "" };
    println!("entrant\tstrategy\thands\tnet chips\tBB/100{extra}");
    for score in scores {
        print!(
            "{}\t{}\t{}\t{}\t{:.2}",
            score.entrant + 1,
            score.strategy.escape_default(),
            score.hands,
            score.net_chips,
            score.bb_per_100()
        );
        if has_external {
            print!("\t{}", score.substitutions);
        }
        println!();
        if let Some(fault) = &score.first_fault {
            eprintln!("Entrant {} first bot fault", score.entrant + 1);
            for line in fault.lines() {
                eprintln!("  {}", line.escape_debug());
            }
        }
    }
}

fn load(path: &Path) -> Result<Bundle, String> {
    Bundle::load(path).map_err(|error| format!("bundle {}: {error}", path.display()))
}
