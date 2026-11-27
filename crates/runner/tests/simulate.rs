use runner::{simulate, Strategy};
use std::process::{Command, Output};

fn cli(entrants: usize, blocks: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pokerbots"));
    command.args(["simulate", "--blocks", blocks, "--seed", "42"]);
    for strategy in ["raise", "call", "fold"].into_iter().cycle().take(entrants) {
        command.args(["--bot", strategy]);
    }
    command.output().unwrap()
}

#[test]
fn twelve_entrants_keep_independent_scores_and_repeat_exactly() {
    let result = cli(12, "2");
    assert!(result.status.success());
    assert_eq!(result.stdout, cli(12, "2").stdout);

    let output = String::from_utf8(result.stdout).unwrap();
    let rows: Vec<Vec<_>> = output
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect())
        .collect();
    assert_eq!(rows.len(), 12);
    assert!(rows.iter().all(|row| row[2] == "2000"));
    let net: Vec<_> = rows
        .iter()
        .map(|row| row[3].parse::<i64>().unwrap())
        .collect();
    assert!(net.windows(2).all(|pair| pair[0] >= pair[1]));
    assert_eq!(net.iter().sum::<i64>(), 0);
    assert!(net.iter().any(|&chips| chips != 0));
    for (row, chips) in rows.iter().zip(net) {
        assert_eq!(row[4], format!("{:.2}", chips as f64 / 2_000.0));
    }
}

#[test]
fn seven_entrants_each_play_six_thousand_hands() {
    let scores = simulate(&[Strategy::Call; 7], 7, 42).unwrap();
    assert_eq!(scores.len(), 7);
    assert!(scores.iter().all(|score| score.hands == 6_000));
    assert_eq!(scores.iter().map(|score| score.net_chips).sum::<i64>(), 0);
}

#[test]
fn rejects_zero_blocks_small_fields_and_incomplete_bye_cycles() {
    for (entrants, blocks, message) in [
        (6, "0", "block count must be positive"),
        (5, "1", "at least six bots"),
        (7, "6", "require a multiple of 7 blocks"),
    ] {
        let result = cli(entrants, blocks);
        assert!(!result.status.success());
        assert!(String::from_utf8(result.stderr).unwrap().contains(message));
    }
}

#[test]
fn concurrent_tables_keep_seeded_scores_and_log_order() {
    let scratch = tempfile::tempdir().unwrap();
    let run = |jobs: &str, file: &str| {
        let path = scratch.path().join(file);
        let mut command = Command::new(env!("CARGO_BIN_EXE_pokerbots"));
        command.args(["simulate", "--blocks", "3", "--seed", "42", "--jobs", jobs]);
        command.arg("--hand-log").arg(&path);
        for strategy in ["raise", "call", "fold"].into_iter().cycle().take(18) {
            command.args(["--bot", strategy]);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let log = std::fs::read(path).unwrap();
        let block_starts: Vec<_> = std::str::from_utf8(&log)
            .unwrap()
            .lines()
            .filter_map(|line| {
                let hand: serde_json::Value = serde_json::from_str(line).unwrap();
                (hand["hand"] == 1).then(|| hand["button"].as_u64().unwrap())
            })
            .collect();
        assert_eq!(block_starts, [0, 1, 2, 1, 2, 3, 2, 3, 4]);
        (output.stdout, log)
    };
    assert_eq!(run("1", "serial.jsonl"), run("2", "parallel.jsonl"));
}

#[test]
fn cli_rounds_minimum_table_hands_to_a_complete_cycle() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pokerbots"));
    command.args([
        "simulate",
        "--min-table-hands",
        "8",
        "--hands-per-block",
        "1",
        "--seed",
        "42",
    ]);
    for _ in 0..7 {
        command.args(["--bot", "call"]);
    }
    let result = command.output().unwrap();
    assert!(result.status.success());
    let output = String::from_utf8(result.stdout).unwrap();
    assert_eq!(output.lines().count(), 8);
    assert!(output
        .lines()
        .skip(1)
        .all(|row| row.split('\t').nth(2) == Some("12")));
}
