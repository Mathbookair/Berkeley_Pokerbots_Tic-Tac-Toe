use clap::{Parser, Subcommand};
use runner::{simulate, Strategy};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "pokerbots", about = "Play local six-handed Tic Tac Toe poker")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run built-in bots for complete 120-hand table blocks.
    Simulate {
        /// Add an entrant using this built-in strategy. Repeat at least six times.
        #[arg(long, value_enum, required = true)]
        bot: Vec<Strategy>,
        /// Number of 120-hand blocks, including any rotating byes.
        #[arg(long)]
        blocks: u32,
        /// Seed used for repeatable seating and deals.
        #[arg(long)]
        seed: u64,
    },
}

fn main() -> ExitCode {
    let Command::Simulate { bot, blocks, seed } = Cli::parse().command;
    let scores = match simulate(&bot, blocks, seed) {
        Ok(scores) => scores,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };

    println!("entrant\tstrategy\thands\tnet chips\tBB/100");
    for score in scores {
        println!(
            "{}\t{}\t{}\t{}\t{:.2}",
            score.entrant + 1,
            score.strategy.name(),
            score.hands,
            score.net_chips,
            score.bb_per_100(),
        );
    }
    ExitCode::SUCCESS
}
