use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anchor_mcp::ops::{self, EditParams, ReadParams, VerifyParams};
use anchor_mcp::review::{self, DiffParams, OutlineParams, SearchParams};
use anchor_mcp::{mcp, store::Workspace};
use clap::{Parser, Subcommand};

/// Read and edit source files with verified anchors.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start the MCP server on stdio
    Mcp {
        /// Directory that the server can open (default: the working directory). Repeatable
        #[arg(long)]
        root: Vec<PathBuf>,
    },
    /// Show symbols and line ranges
    Outline {
        #[arg(required = true)]
        paths: Vec<String>,
        #[arg(long)]
        map: bool,
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Show `path`, `path:10-25`, or `path::Symbol` with anchors
    Read {
        #[arg(required = true)]
        targets: Vec<String>,
        #[arg(long)]
        compact: bool,
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Find lines, with anchors
    Search {
        pattern: String,
        paths: Vec<String>,
        #[arg(long)]
        glob: Option<String>,
        #[arg(long)]
        regex: bool,
        #[arg(short, long)]
        ignore_case: bool,
        #[arg(short = 'C', long, default_value_t = 0)]
        context: usize,
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Apply the JSON of `anchor_edit` from stdin
    Edit {
        #[arg(long)]
        dry_run: bool,
    },
    /// Show changed symbols against a Git revision
    Diff {
        paths: Vec<String>,
        #[arg(long)]
        base: Option<String>,
        #[arg(long)]
        text: bool,
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Check anchors and syntax
    Verify {
        path: String,
        anchors: Vec<String>,
        #[arg(long)]
        version: Option<String>,
    },
}

fn run(command: Command) -> Result<String, String> {
    let cwd = Path::new(".");
    let ws = Workspace::new(cwd, &[])?;
    match command {
        Command::Mcp { mut root } => {
            if root.is_empty() {
                root.push(cwd.into());
            }
            mcp::serve(Workspace::new(cwd, &root)?).map(|_| String::new())
        }
        Command::Outline { paths, map, budget } => {
            review::outline(&ws, &OutlineParams { paths, map, budget })
        }
        Command::Read {
            targets,
            compact,
            budget,
        } => ops::read(
            &ws,
            &ReadParams {
                targets,
                since: None,
                compact,
                budget,
            },
        ),
        Command::Search {
            pattern,
            paths,
            glob,
            regex,
            ignore_case,
            context,
            budget,
        } => review::search(
            &ws,
            &SearchParams {
                pattern,
                paths,
                glob,
                regex,
                ignore_case,
                context,
                budget,
            },
        ),
        Command::Edit { dry_run } => {
            let mut json = String::new();
            std::io::stdin()
                .read_to_string(&mut json)
                .map_err(|e| e.to_string())?;
            let mut p: EditParams = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            p.dry_run |= dry_run;
            ops::edit(&ws, &p)
        }
        Command::Diff {
            paths,
            base,
            text,
            budget,
        } => review::diff(
            &ws,
            &DiffParams {
                paths,
                base,
                text,
                budget,
            },
        ),
        Command::Verify {
            path,
            anchors,
            version,
        } => ops::verify(
            &ws,
            &VerifyParams {
                path,
                version,
                anchors,
            },
        ),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
