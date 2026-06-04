//! `libra stats` command implementation.
//!
//! This command scans the working directory in read-only mode and reports file
//! counts grouped by extension. It deliberately skips repository/build metadata
//! directories so the result reflects user-facing files rather than generated
//! implementation details.

use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::{Path, PathBuf},
};

use clap::Parser;
use serde::Serialize;
use walkdir::{DirEntry, WalkDir};

use crate::utils::{
    error::{CliError, CliResult},
    output::{OutputConfig, emit_json_data},
};

const STATS_EXAMPLES: &str = "\
EXAMPLES:
    libra stats                 Count files in the current directory by extension
    libra stats src             Count files below src/
    libra stats --json          Emit structured JSON output";

#[derive(Parser, Debug)]
#[command(after_help = STATS_EXAMPLES)]
pub struct StatsArgs {
    /// Directory to scan. Defaults to the current working directory.
    #[arg(value_name = "PATH", default_value = ".")]
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatsOutput {
    pub root: PathBuf,
    pub total_files: usize,
    pub extensions: BTreeMap<String, usize>,
}

pub fn execute(args: StatsArgs) {
    if let Err(error) = execute_safe(args, &OutputConfig::default()) {
        error.print_stderr();
    }
}

/// Scan a directory and print file-extension statistics.
///
/// # Side Effects
/// Reads directory metadata only. It never creates, modifies, or deletes files.
///
/// # Errors
/// Returns a CLI I/O error if the target path cannot be read or if writing output
/// fails.
pub fn execute_safe(args: StatsArgs, output: &OutputConfig) -> CliResult<()> {
    let stats = scan_file_stats(&args.path)?;

    if output.is_json() {
        emit_json_data("stats", &stats, output)
    } else if output.quiet {
        Ok(())
    } else {
        let stdout = io::stdout();
        let mut writer = stdout.lock();
        render_human(&stats, &mut writer)
    }
}

pub fn scan_file_stats(root: &Path) -> CliResult<StatsOutput> {
    let mut stats = StatsOutput {
        root: root.to_path_buf(),
        total_files: 0,
        extensions: BTreeMap::new(),
    };

    for entry in WalkDir::new(root).into_iter().filter_entry(should_visit) {
        let entry = entry
            .map_err(|error| CliError::io(format!("failed to read directory entry: {error}")))?;
        if entry.file_type().is_file() {
            add_file(entry.path(), &mut stats);
        }
    }

    Ok(stats)
}

fn render_human(stats: &StatsOutput, writer: &mut impl Write) -> CliResult<()> {
    writeln!(writer, "Files: {}", stats.total_files)
        .map_err(|error| CliError::io(format!("failed to write stats output: {error}")))?;
    writeln!(writer, "Extensions:")
        .map_err(|error| CliError::io(format!("failed to write stats output: {error}")))?;

    for (extension, count) in &stats.extensions {
        writeln!(writer, "  {extension}: {count}")
            .map_err(|error| CliError::io(format!("failed to write stats output: {error}")))?;
    }

    Ok(())
}

fn add_file(path: &Path, stats: &mut StatsOutput) {
    stats.total_files += 1;

    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.is_empty())
        .map(|extension| extension.to_ascii_lowercase())
        .unwrap_or_else(|| "no_extension".to_string());

    *stats.extensions.entry(extension).or_insert(0) += 1;
}

fn should_visit(entry: &DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_none_or(|name| !matches!(name, ".git" | ".libra" | "target"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn scan_file_stats_counts_extensions_and_no_extension() {
        let temp = tempdir().expect("tempdir should be created");
        fs::create_dir_all(temp.path().join("src")).expect("src directory should be created");
        fs::write(temp.path().join("src/main.rs"), "fn main() {}\n").expect("write main.rs");
        fs::write(temp.path().join("README"), "libra\n").expect("write README");
        fs::write(temp.path().join("notes.TXT"), "notes\n").expect("write notes");

        let stats = scan_file_stats(temp.path()).expect("stats scan should succeed");

        assert_eq!(stats.total_files, 3);
        assert_eq!(stats.extensions.get("rs"), Some(&1));
        assert_eq!(stats.extensions.get("txt"), Some(&1));
        assert_eq!(stats.extensions.get("no_extension"), Some(&1));
    }

    #[test]
    fn scan_file_stats_ignores_metadata_and_build_directories() {
        let temp = tempdir().expect("tempdir should be created");
        fs::write(temp.path().join("visible.rs"), "fn main() {}\n").expect("write visible file");
        fs::create_dir_all(temp.path().join(".libra")).expect("create .libra");
        fs::create_dir_all(temp.path().join(".git")).expect("create .git");
        fs::create_dir_all(temp.path().join("target/debug")).expect("create target");
        fs::write(temp.path().join(".libra/index"), "ignored").expect("write .libra file");
        fs::write(temp.path().join(".git/config"), "ignored").expect("write .git file");
        fs::write(temp.path().join("target/debug/app"), "ignored").expect("write target file");

        let stats = scan_file_stats(temp.path()).expect("stats scan should succeed");

        assert_eq!(stats.total_files, 1);
        assert_eq!(stats.extensions.get("rs"), Some(&1));
        assert_eq!(stats.extensions.get("no_extension"), None);
    }
}
