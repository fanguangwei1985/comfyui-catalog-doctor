use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use comfyui_catalog_doctor::{
    analyze_object_info, audit_workflow, benchmark_dir_with_options, clean_synthetic_dir,
    compare_catalogs, create_synthetic_dir, now_unix_seconds, probe_object_info,
    render_html_report,
};
use serde_json::json;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "comfyui-catalog-doctor",
    version,
    about = "Diagnose ComfyUI catalog and input-directory performance locally."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Analyze a JSON file saved from ComfyUI's /object_info endpoint.
    Analyze {
        /// Path to the saved /object_info JSON file (UTF-8 and UTF-16 supported).
        #[arg(long)]
        input: PathBuf,
        /// Number of largest nodes and input-choice lists to include.
        #[arg(long, default_value_t = 20)]
        top: usize,
        /// Write the report to this JSON file instead of stdout.
        #[arg(long)]
        output: Option<PathBuf>,
        /// Also write a self-contained HTML report.
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Compare two complete saved catalog snapshots.
    Compare {
        #[arg(long)]
        before: PathBuf,
        #[arg(long)]
        after: PathBuf,
        #[arg(long, default_value_t = 100)]
        top: usize,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Check workflow node types against a saved server catalog.
    CheckWorkflow {
        #[arg(long)]
        catalog: PathBuf,
        #[arg(long)]
        workflow: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Probe a live ComfyUI /object_info endpoint and analyze its response.
    Probe {
        /// Endpoint URL, for example http://127.0.0.1:8188/object_info.
        #[arg(long)]
        url: String,
        /// Request timeout in seconds (1..=120).
        #[arg(long, default_value_t = 20)]
        timeout: u64,
        /// Number of largest nodes and input-choice lists to include.
        #[arg(long, default_value_t = 20)]
        top: usize,
        /// Write the report to this JSON file instead of stdout.
        #[arg(long)]
        output: Option<PathBuf>,
        /// Also write a self-contained HTML report.
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Benchmark flat directory enumeration like ComfyUI's input dropdowns.
    BenchDir {
        /// Directory to scan. The directory is read-only.
        #[arg(long)]
        path: PathBuf,
        /// Number of measured repetitions (1..=200).
        #[arg(long, default_value_t = 40)]
        rounds: usize,
        /// Number of unmeasured warm-up cycles (0..=20).
        #[arg(long, default_value_t = 3)]
        warmup_rounds: usize,
        /// Write the report to this JSON file instead of stdout.
        #[arg(long)]
        output: Option<PathBuf>,
        /// Also write a self-contained HTML report.
        #[arg(long)]
        html: Option<PathBuf>,
    },
    /// Create a synthetic file tree in a NEW directory for repeatable benchmarks.
    Synth {
        /// New directory to create. Existing directories are never overwritten.
        #[arg(long)]
        path: PathBuf,
        /// Number of synthetic .png files (1..=200000).
        #[arg(long, default_value_t = 5408)]
        files: usize,
        /// Number of subdirectories (0..=10000).
        #[arg(long, default_value_t = 0)]
        dirs: usize,
        /// Bytes written to each synthetic file (0..=4096).
        #[arg(long, default_value_t = 0)]
        bytes_per_file: usize,
        /// Write the creation report to this JSON file instead of stdout.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Remove a synthetic directory only when its ownership marker is present.
    CleanSynth {
        /// Directory created by the synth command.
        #[arg(long)]
        path: PathBuf,
        /// Required explicit confirmation before deleting the marked synthetic directory.
        #[arg(long)]
        confirm: bool,
    },
}

fn read_snapshot(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .with_context(|| format!("could not open {}", path.display()))?
        .take(256 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(
        bytes.len() <= 256 * 1024 * 1024,
        "input exceeds the 256 MiB safety limit"
    );
    Ok(bytes)
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (command_name, report, output, html) = match cli.command {
        Commands::Analyze {
            input,
            top,
            output,
            html,
        } => {
            let bytes = read_snapshot(&input)?;
            let result = analyze_object_info(&bytes, top)?;
            ("analyze", result, output, html)
        }
        Commands::Compare {
            before,
            after,
            top,
            output,
            html,
        } => {
            let result = compare_catalogs(&read_snapshot(&before)?, &read_snapshot(&after)?, top)?;
            ("compare", result, output, html)
        }
        Commands::CheckWorkflow {
            catalog,
            workflow,
            output,
            html,
        } => {
            let result = audit_workflow(&read_snapshot(&catalog)?, &read_snapshot(&workflow)?)?;
            ("check-workflow", result, output, html)
        }
        Commands::Probe {
            url,
            timeout,
            top,
            output,
            html,
        } => {
            let result = probe_object_info(&url, timeout, top)?;
            ("probe", result, output, html)
        }
        Commands::BenchDir {
            path,
            rounds,
            warmup_rounds,
            output,
            html,
        } => {
            let result = benchmark_dir_with_options(&path, rounds, warmup_rounds)?;
            ("bench-dir", result, output, html)
        }
        Commands::Synth {
            path,
            files,
            dirs,
            bytes_per_file,
            output,
        } => {
            let result = create_synthetic_dir(&path, files, dirs, bytes_per_file)?;
            ("synth", result, output, None)
        }
        Commands::CleanSynth { path, confirm } => {
            clean_synthetic_dir(&path, confirm)?;
            println!("Removed marked synthetic directory: {}", path.display());
            return Ok(());
        }
    };

    let envelope = json!({
        "tool": "ComfyUI Catalog Doctor",
        "version": env!("CARGO_PKG_VERSION"),
        "command": command_name,
        "generated_at_unix": now_unix_seconds(),
        "result": report
    });

    if let Some(path) = output {
        let serialized = serde_json::to_string_pretty(&envelope)?;
        fs::write(&path, serialized.as_bytes())
            .with_context(|| format!("could not write {}", path.display()))?;
        println!("JSON report written to {}", path.display());
    } else {
        println!("{}", serde_json::to_string_pretty(&envelope)?);
    }

    if let Some(path) = html {
        fs::write(&path, render_html_report(&envelope).as_bytes())
            .with_context(|| format!("could not write {}", path.display()))?;
        println!("HTML report written to {}", path.display());
    }
    Ok(())
}
