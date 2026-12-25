use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_foundry-rust-template"))
}

#[test]
fn prints_sorted_counts() {
    let output = cli().arg("regions.txt").output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"us-east-1 1\nus-west-2 2\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn missing_file_reports_path() {
    let output = cli().arg("missing/regions.txt").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing/regions.txt"));
    assert!(output.stdout.is_empty());
}

#[test]
fn distinguishes_help_from_invalid_usage() {
    let help = cli().arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(help.stdout.starts_with(b"Usage:"));
    for args in [vec![], vec!["one", "two"]] {
        let invalid = cli().args(args).output().unwrap();
        assert_eq!(invalid.status.code(), Some(2));
        assert_eq!(invalid.stderr, help.stdout);
    }
}
