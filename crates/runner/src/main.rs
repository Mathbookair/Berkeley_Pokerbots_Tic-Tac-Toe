use clap::{Parser, Subcommand, ValueEnum};
use runner::{check_bot, simulate_bots, Bot, Bundle, Strategy};
use std::fs::File;
use std::io::{BufWriter, Write};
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
        /// Write the public record of each hand as JSON Lines.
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
            let bundle = load(&path)?;
            check_bot(&bundle).await.map_err(|error| {
                if error.stderr_tail.is_empty() {
                    error.to_string()
                } else {
                    format!("{error}\nbot stderr: {:?}", error.stderr_tail)
                }
            })?;
            println!("passed: bundle, handshake, and scripted flop, turn, and river decisions");
        }
        Command::Simulate {
            bot,
            blocks,
            seed,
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
            let mut log = hand_log
                .map(|path| {
                    File::create_new(&path)
                        .map(BufWriter::new)
                        .map_err(|error| format!("opening hand log {}: {error}", path.display()))
                })
                .transpose()?;
            let scores = simulate_bots(
                &bots,
                blocks,
                seed,
                log.as_mut().map(|log| log as &mut dyn Write),
            )
            .await
            .map_err(|error| error.to_string())?;
            if let Some(log) = &mut log {
                log.flush()
                    .map_err(|error| format!("flushing hand log: {error}"))?;
            }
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
                if let Some(fault) = score.first_fault {
                    eprintln!("entrant {} first bot fault: {fault:?}", score.entrant + 1);
                }
            }
        }
    }
    Ok(())
}

fn load(path: &Path) -> Result<Bundle, String> {
    Bundle::load(path).map_err(|error| format!("bundle {}: {error}", path.display()))
}
