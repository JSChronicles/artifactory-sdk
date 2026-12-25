use std::process::Command;
fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_artifactory-sdk"));
    cmd.env_remove("JFROG_URL").env_remove("JFROG_ACCESS_TOKEN");
    cmd
}

#[test]
fn help_and_invalid_arguments_need_no_credentials() {
    assert!(cli().arg("--help").output().unwrap().status.success());
    for args in [vec![], vec!["delete"], vec!["ping", "extra"]] {
        assert_eq!(cli().args(args).output().unwrap().status.code(), Some(2));
    }
}

#[test]
fn missing_credentials_fail_before_connecting() {
    let result = cli()
        .arg("ping")
        .env("JFROG_URL", "https://example.invalid")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("JFROG_ACCESS_TOKEN")
    );
}
