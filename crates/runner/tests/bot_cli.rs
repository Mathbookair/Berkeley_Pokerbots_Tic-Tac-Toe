use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

const MANIFEST: &str = "protocol_version = 1\nruntime = \"python3\"\nentrypoint = \"bot.py\"\n";
const STARTER: &str = include_str!("../../../starters/python/bot.py");
const SDK: &str = include_str!("../../../starters/python/pokerbots_sdk.py");

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pokerbots"))
        .args(args)
        .output()
        .unwrap()
}

fn check(path: &Path) -> Output {
    cli(&["check", path.to_str().unwrap()])
}

fn fixture(body: &str) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("bot.toml"), MANIFEST).unwrap();
    fs::write(root.path().join("bot.py"), body).unwrap();
    root
}

fn zip(root: &Path, entries: &[(&str, &str)]) -> PathBuf {
    let path = root.join("bot.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    for &(name, contents) in entries {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path
}

fn script(decision: &str) -> String {
    format!(
        r#"
import json
import sys
import time

def send(message):
    print(json.dumps(message), flush=True)

for line in sys.stdin:
    message = json.loads(line)
    kind = message["type"]
    if kind == "hello":
        send({{"type": "ready", "protocol_version": 1}})
    elif kind == "goodbye":
        break
    elif kind == "request_action":
        request_id = message["request_id"]
        legal = message["legal"]
{decision}
"#
    )
}

fn simulate(path: &Path, log: Option<&Path>) -> Output {
    let bundle = format!("bundle:{}", path.display());
    let mut args = vec![
        "simulate",
        "--bot",
        &bundle,
        "--bot",
        "call",
        "--bot",
        "raise",
        "--bot",
        "fold",
        "--bot",
        "call",
        "--bot",
        "fold",
        "--blocks",
        "1",
        "--seed",
        "42",
        "--hands-per-block",
        "100",
    ];
    if let Some(log) = log {
        args.extend(["--hand-log", log.to_str().unwrap()]);
    }
    cli(&args)
}

#[test]
fn python_folder_and_exact_zip_play_the_same_match() {
    let folder = fixture(STARTER);
    fs::write(folder.path().join("pokerbots_sdk.py"), SDK).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let archive = zip(
        scratch.path(),
        &[
            ("bot.toml", MANIFEST),
            ("bot.py", STARTER),
            ("pokerbots_sdk.py", SDK),
        ],
    );
    for path in [folder.path(), &archive] {
        let checked = check(path);
        assert!(
            checked.status.success(),
            "{}",
            String::from_utf8_lossy(&checked.stderr)
        );
    }

    let hand_log = scratch.path().join("hands.jsonl");
    let from_folder = simulate(folder.path(), Some(&hand_log));
    let from_zip = simulate(&archive, None);
    assert!(
        from_folder.status.success(),
        "{}",
        String::from_utf8_lossy(&from_folder.stderr)
    );
    assert!(
        from_zip.status.success(),
        "{}",
        String::from_utf8_lossy(&from_zip.stderr)
    );
    let scores = |output: &Output| {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .skip(1)
            .map(|line| {
                line.split('\t')
                    .enumerate()
                    .filter(|(column, _)| *column != 1)
                    .map(|(_, value)| value.to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(scores(&from_folder), scores(&from_zip));
    assert!(scores(&from_zip)
        .iter()
        .all(|row| row[1] == "100" && row[4] == "0"));
    assert_eq!(
        scores(&from_zip)
            .iter()
            .map(|row| row[2].parse::<i64>().unwrap())
            .sum::<i64>(),
        0
    );

    let log = fs::read_to_string(&hand_log).unwrap();
    assert_eq!(log.lines().count(), 100);
    assert!(!log.contains("hole_cards") && !log.contains("seed"));
    assert!(log.lines().all(|line| {
        let hand: serde_json::Value = serde_json::from_str(line).unwrap();
        hand["public"]["board"].as_array().unwrap().len() == 9
            && hand["history"]
                .as_array()
                .is_some_and(|history| !history.is_empty())
    }));
}

#[test]
fn check_ignores_stale_ids_and_checks_both_betting_contexts() {
    let root = fixture(&script(
        r#"
        if request_id > 1:
            send({"type": "action", "request_id": request_id - 1, "action": {"kind": "fold"}})
        expected_street = ("flop", "turn", "river")[(request_id - 1) % 3]
        assert message["context"]["street"] == expected_street
        assert legal["can_check"] == (request_id <= 3)
        send({"type": "action", "request_id": request_id, "action": {"kind": "check" if legal["can_check"] else "call"}})"#,
    ));
    let output = check(root.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn check_reports_malformed_illegal_timed_out_and_oversized_actions() {
    for (decision, message) in [
        ("        print('not JSON', flush=True)", "malformed protocol message"),
        ("        send({'type':'action', 'request_id':request_id, 'action':{'kind':'bet_to','amount':1}})", "illegal action"),
        ("        time.sleep(0.4)", "decision timed out"),
        ("        print('!' * (1024 * 1024 + 1), flush=True)", "line exceeds 1 MiB"),
    ] {
        let root = fixture(&script(decision));
        let output = check(root.path());
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("decision:") && stderr.contains(message), "{stderr}");
    }
}

#[test]
fn crash_substitutes_for_the_block_and_keeps_a_bounded_stderr_tail() {
    let root = fixture(&script("        print('x' * 16000 + 'tail-marker', file=sys.stderr, flush=True)\n        sys.exit(1)"));
    let output = simulate(root.path(), None);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("block 1, table 1, hand 1, Flop, action"));
    assert!(stderr.contains("tail-marker"));
    assert!(stderr.len() < 8500);
    let scores = String::from_utf8_lossy(&output.stdout);
    let external = scores.lines().find(|line| line.starts_with("1\t")).unwrap();
    assert!(
        external
            .split('\t')
            .next_back()
            .unwrap()
            .parse::<usize>()
            .unwrap()
            >= 100
    );
}

#[cfg(unix)]
#[test]
fn check_reaps_a_timed_out_bot() {
    let scratch = tempfile::tempdir().unwrap();
    let pid_file = scratch.path().join("pid");
    let quoted = serde_json::to_string(&pid_file).unwrap();
    let root = fixture(&script(&format!(
        "        import os\n        with open({quoted}, 'w') as f: f.write(str(os.getpid()))\n        time.sleep(5)"
    )));
    assert!(!check(root.path()).status.success());
    let pid: libc::pid_t = fs::read_to_string(pid_file).unwrap().parse().unwrap();
    // Signal 0 only queries whether the process exists.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

#[test]
fn rejects_invalid_manifests_unsafe_paths_and_duplicate_zip_entries() {
    let invalid_version = fixture(STARTER);
    fs::write(
        invalid_version.path().join("bot.toml"),
        MANIFEST.replace("= 1", "= 2"),
    )
    .unwrap();
    let result = check(invalid_version.path());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("protocol_version must be 1"));

    let scratch = tempfile::tempdir().unwrap();
    let archive = zip(
        scratch.path(),
        &[
            ("bot.toml", MANIFEST),
            ("../outside.txt", "should not escape"),
        ],
    );
    let result = check(&archive);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("unsafe bundle path"));

    let archive = zip(
        scratch.path(),
        &[
            ("bot.toml", MANIFEST),
            ("bot.py", STARTER),
            ("dup.py", STARTER),
        ],
    );
    let mut data = fs::read(&archive).unwrap();
    let positions: Vec<_> = data
        .windows(6)
        .enumerate()
        .filter_map(|(index, bytes)| (bytes == b"dup.py").then_some(index))
        .collect();
    assert_eq!(positions.len(), 2);
    for index in positions {
        data[index..index + 6].copy_from_slice(b"bot.py");
    }
    fs::write(&archive, data).unwrap();
    let result = check(&archive);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("duplicate"));
}

#[test]
fn rejects_zip_symlinks_and_files_above_the_compressed_limit() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("archive.zip");
    let mut archive = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    archive
        .add_symlink("bot.py", "../outside.py", SimpleFileOptions::default())
        .unwrap();
    archive.finish().unwrap();
    let result = check(&path);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("symlinks"));

    fs::File::create(&path)
        .unwrap()
        .set_len(25 * 1024 * 1024 + 1)
        .unwrap();
    let result = check(&path);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("25 MiB"));
}

#[test]
fn subprocess_state_lasts_one_block() {
    let scratch = tempfile::tempdir().unwrap();
    let completed = scratch.path().join("completed");
    let quoted = serde_json::to_string(&completed).unwrap();
    let root = fixture(&format!(
        r#"
import json
import sys
from pathlib import Path

results = 0
for line in sys.stdin:
    message = json.loads(line)
    kind = message["type"]
    if kind == "hello":
        assert not Path("state").exists()
        Path("state").touch()
        reply = {{"type": "ready", "protocol_version": 1}}
    elif kind == "request_action":
        assert message["context"]["hand"] == results + 1
        act = "check" if message["legal"]["can_check"] else "call"
        reply = {{"type": "action", "request_id": message["request_id"], "action": {{"kind": act}}}}
    elif kind == "hand_result":
        results += 1
        assert message["hand"] == results
        continue
    elif kind == "goodbye":
        with open({quoted}, "a") as output:
            print(results, file=output)
        break
    print(json.dumps(reply), flush=True)
"#
    ));
    let bundle = format!("bundle:{}", root.path().display());
    let output = cli(&[
        "simulate", "--bot", &bundle, "--bot", "call", "--bot", "call", "--bot", "call", "--bot",
        "call", "--bot", "call", "--blocks", "2", "--seed", "7",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(completed).unwrap(), "1000\n1000\n");
    assert!(!root.path().join("state").exists());
}

#[test]
fn practice_checks_and_plays_with_default_opponents() {
    let folder = fixture(STARTER);
    fs::write(folder.path().join("pokerbots_sdk.py"), SDK).unwrap();
    let run = cli(&["practice", folder.path().to_str().unwrap()]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let score = String::from_utf8(run.stdout).unwrap();
    assert_eq!(score.lines().count(), 7);
    assert!(score
        .lines()
        .skip(1)
        .all(|line| line.split('\t').nth(2) == Some("100")));
    let diagnostics = String::from_utf8(run.stderr).unwrap();
    assert!(diagnostics.contains("Check passed"));
    assert!(diagnostics.contains("zero substitutions"));
}

#[test]
fn public_log_links_a_substitution_to_the_action_history() {
    let root = fixture(&script("        sys.exit(1)"));
    let scratch = tempfile::tempdir().unwrap();
    let log = scratch.path().join("hands.jsonl");
    let run = simulate(root.path(), Some(&log));
    assert!(run.status.success());
    let records = fs::read_to_string(log).unwrap();
    let mut found = 0;
    for line in records.lines() {
        let hand: serde_json::Value = serde_json::from_str(line).unwrap();
        for item in hand["substitutions"].as_array().unwrap() {
            let index = usize::try_from(item["action_number"].as_u64().unwrap()).unwrap();
            let action = &hand["history"][index - 1];
            assert_eq!(item["seat"], action["seat"]);
            assert_eq!(item["entrant"], 1);
            assert!(matches!(
                action["action"]["kind"].as_str(),
                Some("check" | "fold")
            ));
            found += 1;
        }
    }
    assert!(found >= 100);
    assert!(!records.contains("hole_cards"));
}

#[test]
fn package_builds_a_checkable_zip_and_refuses_to_overwrite_it() {
    let folder = fixture(STARTER);
    fs::write(folder.path().join("pokerbots_sdk.py"), SDK).unwrap();
    fs::create_dir(folder.path().join("data")).unwrap();
    fs::write(folder.path().join("data/help.txt"), "starter notes").unwrap();
    let output = tempfile::tempdir().unwrap();
    let archive = output.path().join("submission.zip");
    let args = [
        "package",
        folder.path().to_str().unwrap(),
        "--output",
        archive.to_str().unwrap(),
    ];
    let packed = cli(&args);
    assert!(
        packed.status.success(),
        "{}",
        String::from_utf8_lossy(&packed.stderr)
    );
    let bytes = fs::read(&archive).unwrap();
    assert!(check(&archive).status.success());
    assert!(!cli(&args).status.success());
    assert_eq!(fs::read(&archive).unwrap(), bytes);
}

#[test]
fn prepare_saves_the_practiced_zip_and_preserves_existing_output() {
    let folder = fixture(STARTER);
    fs::write(folder.path().join("pokerbots_sdk.py"), SDK).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let output = scratch.path().join("submission.zip");
    let args = [
        "prepare",
        folder.path().to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ];
    let result = cli(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("100 hands of local practice"));
    let bytes = fs::read(&output).unwrap();
    assert!(check(&output).status.success());

    assert!(!cli(&args).status.success());
    assert_eq!(fs::read(&output).unwrap(), bytes);
}

#[test]
fn prepare_does_not_leave_a_zip_when_the_bot_fails_in_practice() {
    let folder = fixture(&script(
        r#"
        if message["context"]["hand"] == 3:
            sys.exit(1)
        action = "check" if legal["can_check"] else "call"
        send({"type": "action", "request_id": request_id, "action": {"kind": action}})"#,
    ));
    let scratch = tempfile::tempdir().unwrap();
    let output = scratch.path().join("submission.zip");
    let result = cli(&[
        "prepare",
        folder.path().to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ]);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("Check passed") && stderr.contains("hand 3"),
        "{stderr}"
    );
    assert!(fs::read_dir(scratch.path()).unwrap().next().is_none());
}

#[test]
fn mixed_external_tables_can_play_concurrently() {
    let folder = fixture(STARTER);
    fs::write(folder.path().join("pokerbots_sdk.py"), SDK).unwrap();
    let bundle = format!("bundle:{}", folder.path().display());
    let output = cli(&[
        "simulate",
        "--bot",
        &bundle,
        "--bot",
        &bundle,
        "--bot",
        &bundle,
        "--bot",
        &bundle,
        "--bot",
        &bundle,
        "--bot",
        &bundle,
        "--bot",
        &bundle,
        "--bot",
        "call",
        "--bot",
        "raise",
        "--bot",
        "fold",
        "--bot",
        "call",
        "--bot",
        "fold",
        "--jobs",
        "2",
        "--blocks",
        "1",
        "--seed",
        "9",
        "--hands-per-block",
        "100",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scores = String::from_utf8(output.stdout).unwrap();
    assert_eq!(scores.lines().count(), 13);
    assert!(scores.lines().skip(1).all(|line| {
        let fields: Vec<_> = line.split('\t').collect();
        fields[2] == "100" && fields[5] == "0"
    }));
}

#[cfg(target_os = "linux")]
#[test]
fn stopping_the_cli_terminates_an_active_bot() {
    use std::process::Stdio;
    use std::thread;
    use std::time::{Duration, Instant};

    let scratch = tempfile::tempdir().unwrap();
    let pid_file = scratch.path().join("active-pid");
    let quoted = serde_json::to_string(&pid_file).unwrap();
    let root = fixture(&format!(
        "import os, sys, time\nsys.stdin.readline()\nwith open({quoted}, 'w') as f: f.write(str(os.getpid()))\ntime.sleep(5)"
    ));
    let mut cli = Command::new(env!("CARGO_BIN_EXE_pokerbots"))
        .arg("check")
        .arg(root.path())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let bot_pid = loop {
        if let Ok(raw_pid) = fs::read_to_string(&pid_file) {
            if let Ok(pid) = raw_pid.parse::<libc::pid_t>() {
                break pid;
            }
        }
        if Instant::now() >= deadline {
            let _ = cli.kill();
            let _ = cli.wait();
            panic!("the local bot did not reach its first decision");
        }
        thread::sleep(Duration::from_millis(10));
    };

    assert_eq!(
        unsafe { libc::kill(cli.id() as libc::pid_t, libc::SIGTERM) },
        0
    );
    let stopped = cli.wait_with_output().unwrap();
    assert_eq!(
        stopped.status.code(),
        Some(143),
        "{}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    assert!(String::from_utf8_lossy(&stopped.stderr).contains("Stopped the local run."));

    let deadline = Instant::now() + Duration::from_secs(2);
    let proc_stat = format!("/proc/{bot_pid}/stat");
    while let Ok(stat) = fs::read_to_string(&proc_stat) {
        // A reparented child can briefly be a zombie while the system reaps it.
        if stat
            .rsplit_once(") ")
            .is_some_and(|(_, fields)| fields.starts_with('Z'))
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "local bot {bot_pid} is still running"
        );
        thread::sleep(Duration::from_millis(10));
    }
}
