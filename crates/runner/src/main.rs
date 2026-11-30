use clap::{Parser, Subcommand, ValueEnum};
use runner::{
    check_bot, practice_roster, simulate_with_block_length, validate_submission, Bot, Bundle,
    Score, Strategy, HANDS_PER_BLOCK, MAX_HANDS_PER_BLOCK, PRACTICE_HANDS,
};
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const DEFAULT_PRACTICE_SEED: u64 = 42;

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
    /// Validate a submission ZIP in the dedicated Linux worker sandbox.
    ValidateSubmission {
        path: PathBuf,
        /// Locally provisioned runtime image ID in sha256:... form.
        #[arg(long)]
        image: String,
    },
    /// Package a bot folder as a submission ZIP.
    Package {
        folder: PathBuf,
        #[arg(long, short)]
        output: PathBuf,
    },
    /// Package a bot, practice the exact ZIP, and save it if practice succeeds.
    Prepare {
        folder: PathBuf,
        /// A new ZIP path. Existing files are preserved.
        #[arg(long, short)]
        output: PathBuf,
    },
    /// Check a bot, then play it against five built-in opponents.
    Practice {
        path: PathBuf,
        /// Number of table blocks.
        #[arg(long, default_value_t = 1)]
        blocks: u32,
        /// Hands at one table before processes restart and seats rotate.
        #[arg(long, default_value_t = PRACTICE_HANDS, value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_HANDS_PER_BLOCK)))]
        hands_per_block: u32,
        /// Seed used for repeatable seating and deals.
        #[arg(long, default_value_t = DEFAULT_PRACTICE_SEED)]
        seed: u64,
        /// Write public actions, substituted decisions, and payouts as JSON Lines.
        #[arg(long)]
        hand_log: Option<PathBuf>,
    },
    /// Run a local match for complete table blocks.
    Simulate {
        /// A built-in (fold, call, raise) or bundle:PATH. Repeat at least six times.
        #[arg(long, required = true)]
        bot: Vec<String>,
        /// Number of table blocks, including any rotating byes.
        #[arg(
            long,
            required_unless_present = "min_table_hands",
            conflicts_with = "min_table_hands"
        )]
        blocks: Option<u32>,
        /// Minimum table hands across the field, rounded up to a complete bye cycle.
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
        min_table_hands: Option<u64>,
        /// Hands at one table before processes restart and seats rotate.
        #[arg(long, default_value_t = HANDS_PER_BLOCK, value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_HANDS_PER_BLOCK)))]
        hands_per_block: u32,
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
    let command = Cli::parse().command;
    if let Command::ValidateSubmission { path, image } = command {
        let report = validate_submission(&path, &image, shutdown_signal()).await;
        if let Err(error) = serde_json::to_writer(std::io::stdout().lock(), &report) {
            eprintln!("could not write validation report: {error}");
            return ExitCode::from(2);
        }
        println!();
        return ExitCode::from(report.exit_code());
    }
    let result = tokio::select! {
        biased;
        interrupted = shutdown_signal() => {
            match interrupted {
                Ok(status) => {
                    eprintln!("Stopped the local run.");
                    return ExitCode::from(status);
                }
                Err(error) => Err(format!("could not listen for shutdown: {error}")),
            }
        }
        result = run(command) => result,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            for (index, line) in error.lines().enumerate() {
                let prefix = if index == 0 { "error: " } else { "" };
                eprintln!("{prefix}{}", line.escape_debug());
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(unix)]
async fn shutdown_signal() -> std::io::Result<u8> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let status = Arc::new(AtomicUsize::new(0));
    signal_hook::flag::register_usize(libc::SIGINT, Arc::clone(&status), 130)?;
    signal_hook::flag::register_usize(libc::SIGTERM, Arc::clone(&status), 143)?;
    loop {
        let code = status.load(Ordering::Relaxed);
        if code != 0 {
            return Ok(code as u8);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() -> std::io::Result<u8> {
    tokio::signal::ctrl_c().await.map(|()| 130)
}

async fn run(command: Command) -> Result<(), String> {
    match command {
        Command::ValidateSubmission { .. } => {
            unreachable!("worker commands run with their own shutdown")
        }
        Command::Check { path } => {
            validate(&load(&path)?).await?;
            println!("passed: bundle, handshake, and scripted flop, turn, and river decisions");
        }
        Command::Package { folder, output } => {
            load_folder(&folder)?
                .write_zip(&output)
                .map_err(|error| format!("writing ZIP {}: {error}", output.display()))?;
            println!(
                "Created {}. Run pokerbots practice on this ZIP before submitting it.",
                output.display()
            );
        }
        Command::Prepare { folder, output } => {
            match fs::symlink_metadata(&output) {
                Ok(_) => return Err(format!("output already exists: {}", output.display())),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("checking {}: {error}", output.display())),
            }
            let archive = load_folder(&folder)?
                .stage_zip(&output)
                .map_err(|error| format!("creating ZIP {}: {error}", output.display()))?;
            let bundle = load(archive.path())?;
            practice(bundle, 1, PRACTICE_HANDS, DEFAULT_PRACTICE_SEED, None).await?;
            archive
                .persist_noclobber(&output)
                .map_err(|error| format!("saving {}: {}", output.display(), error.error))?;
            println!(
                "Prepared {} after {PRACTICE_HANDS} hands of local practice.",
                output.display()
            );
        }
        Command::Practice {
            path,
            blocks,
            hands_per_block,
            seed,
            hand_log,
        } => {
            if blocks == 0 {
                return Err("the block count must be positive".into());
            }
            practice(load(&path)?, blocks, hands_per_block, seed, hand_log).await?;
        }
        Command::Simulate {
            bot,
            blocks,
            min_table_hands,
            hands_per_block,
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
            let blocks = match min_table_hands {
                Some(target) => runner::schedule::Schedule::blocks_for_target(
                    bots.len(),
                    hands_per_block,
                    target,
                )
                .map_err(|error| error.to_string())?,
                None => blocks.expect("clap requires a block count or a target"),
            };
            let has_external = bots.iter().any(|bot| matches!(bot, Bot::Bundle(_)));
            let scores = play(&bots, blocks, seed, jobs, hands_per_block, hand_log).await?;
            print_scores(&scores, has_external);
        }
    }
    Ok(())
}

async fn practice(
    bundle: Bundle,
    blocks: u32,
    hands_per_block: u32,
    seed: u64,
    hand_log: Option<PathBuf>,
) -> Result<(), String> {
    validate(&bundle).await?;
    eprintln!("Check passed. Playing {blocks} block(s) of {hands_per_block} hands against five built-in opponents.");
    let bots = practice_roster(bundle);
    let scores = play(
        &bots,
        blocks,
        seed,
        NonZeroUsize::MIN,
        hands_per_block,
        hand_log,
    )
    .await?;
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
            fault.lines().next().unwrap_or(fault)
        ));
    }
    eprintln!(
        "Your bot played {} hands at {:.2} BB/100 with zero substitutions.",
        bot.hands,
        bot.bb_per_100()
    );
    Ok(())
}

async fn validate(bundle: &Bundle) -> Result<(), String> {
    check_bot(bundle).await.map_err(|error| {
        if error.stderr_tail.is_empty() {
            error.to_string()
        } else {
            format!("{error}\nbot stderr:\n{}", error.stderr_tail)
        }
    })
}

async fn play(
    bots: &[Bot],
    blocks: u32,
    seed: u64,
    jobs: NonZeroUsize,
    hands_per_block: u32,
    hand_log: Option<PathBuf>,
) -> Result<Vec<Score<String>>, String> {
    let mut log = hand_log
        .map(|path| {
            File::create_new(&path)
                .map(BufWriter::new)
                .map_err(|error| format!("opening hand log {}: {error}", path.display()))
        })
        .transpose()?;
    let scores = simulate_with_block_length(
        bots,
        blocks,
        seed,
        jobs,
        hands_per_block,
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

fn load_folder(path: &Path) -> Result<Bundle, String> {
    if !path.is_dir() {
        return Err(format!("expected a bot folder: {}", path.display()));
    }
    load(path)
}
