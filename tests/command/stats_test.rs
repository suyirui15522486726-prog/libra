//! Integration tests for the `libra stats` command.

use std::fs;

use tempfile::tempdir;

use super::{assert_cli_success, parse_json_stdout, run_libra_command};

#[test]
fn stats_cli_counts_extensions_in_workdir() {
    let repo = tempdir().expect("tempdir should be created");
    fs::create_dir_all(repo.path().join("src")).expect("src directory should be created");
    fs::write(repo.path().join("src/main.rs"), "fn main() {}\n").expect("write main.rs");
    fs::write(repo.path().join("src/lib.rs"), "pub fn lib() {}\n").expect("write lib.rs");
    fs::write(repo.path().join("README"), "readme\n").expect("write README");
    fs::write(repo.path().join("notes.txt"), "notes\n").expect("write notes");

    let output = run_libra_command(&["stats"], repo.path());
    assert_cli_success(&output, "stats should succeed outside a libra repository");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Files: 4"),
        "stats output should include total file count: {stdout}"
    );
    assert!(
        stdout.contains("rs: 2"),
        "stats output should include rs extension count: {stdout}"
    );
    assert!(
        stdout.contains("txt: 1"),
        "stats output should include txt extension count: {stdout}"
    );
    assert!(
        stdout.contains("no_extension: 1"),
        "stats output should include no_extension count: {stdout}"
    );
}

#[test]
fn stats_cli_ignores_libra_and_target_directories() {
    let repo = tempdir().expect("tempdir should be created");
    fs::write(repo.path().join("visible.rs"), "fn main() {}\n").expect("write visible.rs");
    fs::create_dir_all(repo.path().join(".libra")).expect("create .libra");
    fs::create_dir_all(repo.path().join("target/debug")).expect("create target");
    fs::write(repo.path().join(".libra/index"), "ignored").expect("write .libra file");
    fs::write(repo.path().join("target/debug/app"), "ignored").expect("write target file");

    let output = run_libra_command(&["stats"], repo.path());
    assert_cli_success(&output, "stats should ignore generated directories");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Files: 1"),
        "stats output should count only visible file: {stdout}"
    );
    assert!(
        stdout.contains("rs: 1"),
        "stats output should include visible rs file: {stdout}"
    );
    assert!(
        !stdout.contains("no_extension:"),
        "ignored files should not appear in stats output: {stdout}"
    );
}

#[test]
fn stats_cli_json_outputs_extension_map() {
    let repo = tempdir().expect("tempdir should be created");
    fs::write(repo.path().join("main.rs"), "fn main() {}\n").expect("write main.rs");
    fs::write(repo.path().join("Cargo.toml"), "[package]\n").expect("write Cargo.toml");

    let output = run_libra_command(&["stats", "--json"], repo.path());
    assert_cli_success(&output, "stats --json should succeed");

    let json = parse_json_stdout(&output);
    assert_eq!(json["command"], "stats");
    assert_eq!(json["data"]["total_files"], 2);
    assert_eq!(json["data"]["extensions"]["rs"], 1);
    assert_eq!(json["data"]["extensions"]["toml"], 1);
}
