use clap::{Args, Parser, Subcommand};
mod diagnostics;
mod flux_build;
mod issues;
mod measure_panics;
use serde_json::json;
use std::{
    collections::HashMap,
    env,
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

/// Read checkout identity when recording invocation metadata; not a proof check.
fn revision(path: &Path) -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(path)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Capture command invocations and raw output. Claude drives the pipeline.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// File, update, or list run-local todos and generate ISSUES.md.
    Issues(issues::Issues),
    /// Run a command and save its invocation, raw output, and result.
    Record(Record),
    /// Run cargo flux and save raw output, result, and an error report.
    Flux(Flux),
    /// Parse saved Flux logs into an error report on stdout, without rerunning Flux.
    ParseFlux(ParseFlux),
    /// Reject recorded Flux runs with crashes, interruptions, or invocation failures.
    GateFlux(GateFlux),
    /// Build Flux from the pin plus the reviewed patch series and optional candidates.
    FluxBuild(flux_build::FluxBuild),
    /// List diagnostics a candidate run lost or gained relative to a base run.
    DiffFlux(DiffFlux),
    /// Inventory recognized panic transfers in an ELF binary's assembly.
    MeasurePanics(measure_panics::MeasurePanics),
}

#[derive(Args)]
struct Record {
    /// Working directory for the command.
    #[arg(long)]
    repo: PathBuf,
    /// New output directory; its parent must already exist.
    #[arg(long)]
    output: PathBuf,
    /// Executable and arguments, passed directly without shell interpretation.
    #[arg(last = true, required = true, num_args = 1..)]
    command: Vec<String>,
    /// Environment overrides for the child, saved in invocation.json.
    #[arg(skip)]
    env: Vec<(String, OsString)>,
    /// Identity of a patched Flux build, saved in invocation.json.
    #[arg(skip)]
    flux_identity: Option<serde_json::Value>,
}

#[derive(Args)]
struct Flux {
    /// Repository root in which to run cargo flux.
    #[arg(long)]
    repo: PathBuf,
    /// New output directory; its parent must already exist.
    #[arg(long)]
    output: PathBuf,
    /// A `fourgate flux-build` directory to run instead of the cargo-flux on PATH.
    /// Its flux-identity.json is copied into the recording.
    #[arg(long)]
    flux_build: Option<PathBuf>,
    /// Additional arguments passed directly to cargo flux.
    #[arg(last = true)]
    args: Vec<String>,
}

#[derive(Args)]
struct GateFlux {
    /// Recording directory containing stdout.log, stderr.log, and optional result.json.
    #[arg(long)]
    input: PathBuf,
    /// Also fail if the run used a Flux build with unreviewed (candidate) patches.
    #[arg(long)]
    require_reviewed_flux: bool,
}

#[derive(Args)]
struct DiffFlux {
    /// Recording made with the reference Flux, usually the unpatched pin.
    #[arg(long)]
    base: PathBuf,
    /// Recording of the same target and invocation made with the patched build.
    #[arg(long)]
    candidate: PathBuf,
}

#[derive(Args)]
struct ParseFlux {
    /// Recording directory containing stdout.log, stderr.log, and optional result.json.
    #[arg(long)]
    input: PathBuf,
}

fn parse_flux(args: ParseFlux) -> Result<i32, Box<dyn std::error::Error>> {
    let report = diagnostics::read_report(&args.input)?;
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &report)?;
    writeln!(stdout)?;
    Ok(0)
}

fn recorded_identity(run: &Path) -> Result<Option<flux_build::FluxIdentity>, String> {
    match fs::read(run.join("flux-identity.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("{}/flux-identity.json: {e}", run.display())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}/flux-identity.json: {error}", run.display())),
    }
}

fn gate_flux(args: GateFlux) -> Result<i32, Box<dyn std::error::Error>> {
    let identity = recorded_identity(&args.input)?;
    match &identity {
        Some(identity) => println!("{}", identity.summary()),
        None => println!("Flux build not recorded (assumed the installed pinned vendor/flux)"),
    }
    if args.require_reviewed_flux
        && let Some(identity) = &identity
        && identity.candidates().next().is_some()
    {
        return Err("Flux interruption gate failed: run used unreviewed Flux patches".into());
    }
    // Reparse original evidence rather than trusting a stale or edited errors.json.
    let report = diagnostics::read_report(&args.input)?;
    if !report.complete {
        return Err(format!(
            "Flux interruption gate failed: {}",
            serde_json::to_string(&report.incomplete_reasons)?
        )
        .into());
    }
    println!("Flux interruption gate passed");
    Ok(0)
}

/// Diagnostics are matched by kind, code, message, and primary span. Losing one
/// the base reported is what a patch that made Flux accept too much looks like,
/// so the command exits nonzero and a human must explain each loss.
fn diff_flux(args: DiffFlux) -> Result<i32, Box<dyn std::error::Error>> {
    let base = diagnostics::read_report(&args.base)?;
    let candidate = diagnostics::read_report(&args.candidate)?;
    let key = |error: &diagnostics::FluxError| {
        let span = error
            .spans
            .iter()
            .find(|s| s.primary)
            .or(error.spans.first());
        json!({
            "message": error.message, "code": error.code,
            "file": span.map(|s| &s.file), "line": span.map(|s| s.line_start),
            "column": span.map(|s| s.column_start),
        })
        .to_string()
    };
    let count = |report: &diagnostics::ErrorReport| {
        let mut counts = HashMap::<String, i64>::new();
        for error in &report.errors {
            if matches!(error.kind, diagnostics::ErrorKind::Diagnostic) {
                *counts.entry(key(error)).or_default() += 1;
            }
        }
        counts
    };
    let (before, after) = (count(&base), count(&candidate));
    let difference = |a: &HashMap<String, i64>, b: &HashMap<String, i64>| {
        let mut out: Vec<serde_json::Value> = a
            .iter()
            .filter_map(|(k, n)| {
                let missing = n - b.get(k).copied().unwrap_or(0);
                (missing > 0).then(|| {
                    let mut v: serde_json::Value = serde_json::from_str(k).unwrap();
                    v["count"] = missing.into();
                    v
                })
            })
            .collect();
        out.sort_by_key(|v| v.to_string());
        out
    };
    let lost = difference(&before, &after);
    let gained = difference(&after, &before);
    let report = json!({
        "base_complete": base.complete, "candidate_complete": candidate.complete,
        "base_flux": recorded_identity(&args.base)?.map(|i| i.summary()),
        "candidate_flux": recorded_identity(&args.candidate)?.map(|i| i.summary()),
        "lost": lost, "gained": gained,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(if lost.is_empty() { 0 } else { 2 })
}

/// Capture a build, Flux run, or other command without interpreting its output.
/// Save the invocation, run the supplied command, then save its raw output and
/// exit status. Claude reads the logs to decide the next step; this function
/// does not interpret diagnostics or decide whether verification succeeded.
fn record(args: Record) -> Result<i32, Box<dyn std::error::Error>> {
    let repo = fs::canonicalize(&args.repo)?;
    let task = &args.output;
    // Never overwrite a previous attempt's evidence.
    fs::create_dir(task)?;
    let task = fs::canonicalize(task)?;
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let command = &args.command;
    let flux = Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/flux");
    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&repo)
        .output()?;
    let invocation = json!({
        "schema_version": 1, "timestamp_ms": timestamp,
        "cwd": repo, "argv": command, "target_revision": revision(&repo),
        "target_status": String::from_utf8_lossy(&dirty.stdout),
        "flux_revision": revision(&flux),
        "flux_build": args.flux_identity,
        "environment_overrides": args.env.iter().map(|(k, v)| (k.clone(), v.to_string_lossy().into_owned())).collect::<HashMap<_, _>>(),
        "environment": {"RUSTUP_TOOLCHAIN": env::var("RUSTUP_TOOLCHAIN").ok(), "RUSTFLAGS": env::var("RUSTFLAGS").ok()},
        "note": "Environment is partial; keep other prerequisites in the Claude transcript. Never record secrets."
    });
    fs::write(
        task.join("invocation.json"),
        serde_json::to_vec_pretty(&invocation)?,
    )?;
    let stdout = fs::File::create(task.join("stdout.log"))?;
    let stderr = fs::File::create(task.join("stderr.log"))?;
    let result = Command::new(&command[0])
        .args(&command[1..])
        .current_dir(&repo)
        .envs(args.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr)
        .status();
    let (code, error) = match result {
        Ok(status) => (status.code(), None),
        Err(error) => (None, Some(error.to_string())),
    };
    fs::write(
        task.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "exit_code": code, "launch_error": error,
            "finished_at_ms": SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
        }))?,
    )?;
    println!("{}", task.display());
    Ok(code.unwrap_or(1))
}

fn flux(args: Flux) -> Result<i32, Box<dyn std::error::Error>> {
    let output = args.output;
    let (identity, env) = match &args.flux_build {
        Some(build) => {
            let (identity, env) = flux_build::load(build)?;
            println!("{}", identity.summary());
            (Some(identity), env)
        }
        None => (None, vec![]),
    };
    let code = record(Record {
        env,
        flux_identity: identity.as_ref().map(serde_json::to_value).transpose()?,
        repo: args.repo,
        output: output.clone(),
        command: ["cargo", "flux", "--message-format=json"]
            .map(String::from)
            .into_iter()
            .chain(args.args)
            .collect(),
    })?;
    if let Some(identity) = &identity {
        fs::write(
            output.join("flux-identity.json"),
            serde_json::to_vec_pretty(identity)?,
        )?;
    }
    let report = diagnostics::read_report(&output)?;
    fs::write(
        output.join("errors.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(code)
}

fn main() {
    let result = match Cli::parse().command {
        Action::Issues(args) => issues::run(args).map(|()| 0).map_err(Into::into),
        Action::Record(args) => record(args),
        Action::Flux(args) => flux(args),
        Action::ParseFlux(args) => parse_flux(args),
        Action::GateFlux(args) => gate_flux(args),
        Action::FluxBuild(args) => flux_build::run(args),
        Action::DiffFlux(args) => diff_flux(args),
        Action::MeasurePanics(args) => measure_panics::run(args).map(|()| 0),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            let _ = writeln!(io::stderr(), "fourgate: {error}");
            std::process::exit(1);
        }
    }
}
