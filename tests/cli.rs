// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

use assert_cmd::Command;

fn cli(config: &std::path::Path) -> Command {
    let mut command = Command::cargo_bin("photo-triage-tool").unwrap();
    command.arg("--config").arg(config);
    command
}

#[test]
fn init_then_scan_and_verify_run_from_the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("photo-triage-tool/config.toml");
    let root = dir.path().join("archive");
    cli(&config).arg("init").assert().success();
    let template = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        &config,
        format!("root = \"{}\"\n{template}", root.display()),
    )
    .unwrap();
    cli(&config).arg("init").assert().success();

    cli(&config).arg("scan").assert().success();
    let empty = dir.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    cli(&config).arg("verify").arg(&empty).assert().success();
    let stranger = dir.path().join("x.bin");
    std::fs::write(&stranger, b"x").unwrap();
    cli(&config).arg("verify").arg(&stranger).assert().code(2);
}

#[test]
fn a_missing_archive_and_bad_arguments_fail() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        format!("root = \"{}\"\n", dir.path().join("none").display()),
    )
    .unwrap();
    cli(&config).arg("scan").assert().code(1);
    cli(&config).arg("verify").assert().code(2);
}
