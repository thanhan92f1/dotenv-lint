use clap::{Parser, ValueEnum};
use dotenv_lint::{lint, mask, Report, Severity, CODES};
use serde::Serialize;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// Lint .env files: syntax, duplicate and invalid keys, quoting problems and
/// drift against an example file. Values are never printed.
///
/// Exit status: 0 no errors, 1 errors found (or warnings with --strict),
/// 2 usage or I/O error.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Cli {
    /// Files to check ("-" reads standard input). Defaults to .env
    files: Vec<PathBuf>,

    /// Example/template file whose keys must all be present
    #[arg(short, long, value_name = "FILE")]
    example: Option<PathBuf>,

    /// Output format
    #[arg(short, long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Treat warnings as errors for the exit status
    #[arg(long)]
    strict: bool,

    /// Do not report this diagnostic code (repeatable)
    #[arg(long, value_name = "CODE")]
    ignore: Vec<String>,

    /// Hide info-level diagnostics in text output
    #[arg(short, long)]
    quiet: bool,

    /// List keys with masked values instead of linting
    #[arg(long)]
    list_keys: bool,

    /// Print all diagnostic codes and exit
    #[arg(long)]
    list_codes: bool,
}

#[derive(Serialize)]
struct FileOut<'a> {
    path: String,
    keys: usize,
    #[serde(flatten)]
    report: &'a Report,
}

#[derive(Serialize)]
struct Out<'a> {
    files: Vec<FileOut<'a>>,
    errors: usize,
    warnings: usize,
}

fn read(path: &PathBuf) -> std::io::Result<String> {
    if path.as_os_str() == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s)?;
        Ok(s)
    } else {
        let bytes = std::fs::read(path)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if cli.list_codes {
        for (code, sev, desc) in CODES {
            println!("{code:<22} {sev:<8} {desc}");
        }
        return ExitCode::SUCCESS;
    }
    for code in &cli.ignore {
        if !CODES.iter().any(|(c, _, _)| c == code) {
            eprintln!("dotenv-lint: unknown diagnostic code {code:?} (see --list-codes)");
            return ExitCode::from(2);
        }
    }

    let files = if cli.files.is_empty() {
        vec![PathBuf::from(".env")]
    } else {
        cli.files.clone()
    };
    let example = match &cli.example {
        Some(p) => match read(p) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("dotenv-lint: {}: {e}", p.display());
                return ExitCode::from(2);
            }
        },
        None => None,
    };

    let mut reports = Vec::new();
    for path in &files {
        match read(path) {
            Ok(text) => {
                let mut r = lint(&text, example.as_deref());
                r.diagnostics
                    .retain(|d| !cli.ignore.iter().any(|c| c == d.code));
                reports.push((path.display().to_string(), r));
            }
            Err(e) => {
                eprintln!("dotenv-lint: {}: {e}", path.display());
                return ExitCode::from(2);
            }
        }
    }

    if cli.list_keys {
        for (path, r) in &reports {
            if reports.len() > 1 {
                println!("{path}:");
            }
            for e in &r.entries {
                println!("{}={}", e.key, mask(&e.value));
            }
        }
        return ExitCode::SUCCESS;
    }

    let errors: usize = reports.iter().map(|(_, r)| r.count(Severity::Error)).sum();
    let warnings: usize = reports
        .iter()
        .map(|(_, r)| r.count(Severity::Warning))
        .sum();

    match cli.format {
        Format::Json => {
            let out = Out {
                files: reports
                    .iter()
                    .map(|(p, r)| FileOut {
                        path: p.clone(),
                        keys: r.entries.len(),
                        report: r,
                    })
                    .collect(),
                errors,
                warnings,
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&out).expect("serializable")
            );
        }
        Format::Text => {
            for (path, r) in &reports {
                for d in &r.diagnostics {
                    if cli.quiet && d.severity == Severity::Info {
                        continue;
                    }
                    println!(
                        "{path}:{}: {}[{}]: {}",
                        d.line, d.severity, d.code, d.message
                    );
                }
            }
            println!(
                "{} file(s) checked: {errors} error(s), {warnings} warning(s)",
                reports.len()
            );
        }
    }

    if errors > 0 || (cli.strict && warnings > 0) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
