//! Build Flux from the pinned gitlink plus a patch series, without touching
//! `vendor/flux` or any globally installed Flux.
//!
//! Reviewed patches are listed in `flux-patches/series` and committed to this
//! repository; they get there only through a human-reviewed pull request.
//! Candidate patches are unreviewed agent work passed with `--candidate`. A build
//! that applies any candidate is provisional, and its identity says so.

use crate::{Record, record};
use clap::Args;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

/// Written to `flux-identity.json` in a build and copied into each recording that uses it.
#[derive(Debug, Serialize, Deserialize)]
pub struct FluxIdentity {
    pub schema_version: u32,
    /// The `vendor/flux` gitlink the patches were applied to.
    pub pin: String,
    /// HEAD of the patched source tree after applying every patch.
    pub patched_revision: String,
    /// The fourgate revision whose `flux-patches/series` was applied.
    pub fourgate_revision: Option<String>,
    /// In application order: the reviewed series, then candidates.
    pub patches: Vec<AppliedPatch>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppliedPatch {
    pub path: PathBuf,
    pub sha256: String,
    /// True only for committed entries of `flux-patches/series`.
    pub reviewed: bool,
}

impl FluxIdentity {
    pub fn candidates(&self) -> impl Iterator<Item = &AppliedPatch> {
        self.patches.iter().filter(|patch| !patch.reviewed)
    }

    pub fn summary(&self) -> String {
        let reviewed = self.patches.iter().filter(|p| p.reviewed).count();
        let candidates = self.candidates().count();
        let mut text = format!(
            "Flux pin {} + {reviewed} reviewed patch(es), {candidates} candidate patch(es)",
            short(&self.pin)
        );
        if candidates > 0 {
            text.push_str(" (PROVISIONAL: unreviewed Flux changes)");
        }
        text
    }
}

fn short(revision: &str) -> &str {
    revision.get(..12).unwrap_or(revision)
}

#[derive(Args)]
pub struct FluxBuild {
    /// New directory for the patched source (src/), install (bin/, home/.flux),
    /// recorded install logs (install/), env.sh, and flux-identity.json.
    #[arg(long)]
    output: PathBuf,
    /// Unreviewed patch (git format-patch output against the pin), applied after
    /// the reviewed series. Repeatable; applied in the order given.
    #[arg(long = "candidate")]
    candidates: Vec<PathBuf>,
    /// Prepare the patched source and identity without building or installing.
    #[arg(long)]
    source_only: bool,
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn git(dir: &Path, args: &[&str]) -> io::Result<String> {
    let output = Command::new("git").args(args).current_dir(dir).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "git {} failed in {}: {}",
            args.join(" "),
            dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Entries of `flux-patches/series`, relative to the repository root.
pub fn reviewed_series(root: &Path) -> io::Result<Vec<PathBuf>> {
    let series = root.join("flux-patches/series");
    let text = match fs::read_to_string(&series) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error),
    };
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| Path::new("flux-patches").join(line))
        .collect())
}

fn sha256(path: &Path) -> io::Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}

pub fn run(args: FluxBuild) -> Result<i32, Box<dyn std::error::Error>> {
    let root = root();
    let pin = git(&root, &["rev-parse", "HEAD:vendor/flux"])?;
    let checkout = git(&root.join("vendor/flux"), &["rev-parse", "HEAD"])?;
    if checkout != pin {
        return Err(format!(
            "vendor/flux is at {checkout}, not its gitlink {pin}; restore the pin first"
        )
        .into());
    }
    let series = reviewed_series(&root)?;
    // A reviewed patch is one committed here; local edits are not reviewed.
    let mut tracked = vec!["status", "--porcelain", "--", "flux-patches/series"];
    let names: Vec<String> = series.iter().map(|p| p.display().to_string()).collect();
    tracked.extend(names.iter().map(String::as_str));
    let dirty = git(&root, &tracked)?;
    if !dirty.is_empty() {
        return Err(format!(
            "flux-patches has uncommitted changes; pass unreviewed patches with --candidate:\n{dirty}"
        )
        .into());
    }
    let candidates = args
        .candidates
        .iter()
        .map(fs::canonicalize)
        .collect::<io::Result<Vec<_>>>()?;

    fs::create_dir(&args.output)?;
    let output = fs::canonicalize(&args.output)?;
    let src = output.join("src");
    let vendor = root.join("vendor/flux");
    git(
        &output,
        &[
            "clone",
            "--quiet",
            "--no-checkout",
            &vendor.display().to_string(),
            "src",
        ],
    )?;
    git(&src, &["checkout", "--quiet", "--detach", &pin])?;
    // No remote: nothing built here can be pushed anywhere by accident.
    git(&src, &["remote", "remove", "origin"])?;

    let mut patches = Vec::new();
    let applied = series
        .iter()
        .map(|path| (root.join(path), path.clone(), true))
        .chain(
            candidates
                .iter()
                .map(|path| (path.clone(), path.clone(), false)),
        );
    for (file, recorded, reviewed) in applied {
        let am = Command::new("git")
            .args([
                "-c",
                "user.name=fourgate",
                "-c",
                "user.email=fourgate@localhost",
                "am",
                "--quiet",
                "--keep-cr",
            ])
            .arg(&file)
            .current_dir(&src)
            .output()?;
        if !am.status.success() {
            let _ = git(&src, &["am", "--abort"]);
            return Err(format!(
                "patch {} does not apply to pin {pin}: {}",
                file.display(),
                String::from_utf8_lossy(&am.stderr).trim()
            )
            .into());
        }
        patches.push(AppliedPatch {
            path: recorded,
            sha256: sha256(&file)?,
            reviewed,
        });
    }
    let identity = FluxIdentity {
        schema_version: 1,
        pin,
        patched_revision: git(&src, &["rev-parse", "HEAD"])?,
        fourgate_revision: git(&root, &["rev-parse", "HEAD"]).ok(),
        patches,
    };
    fs::write(
        output.join("flux-identity.json"),
        serde_json::to_vec_pretty(&identity)?,
    )?;
    let home = output.join("home");
    fs::write(
        output.join("env.sh"),
        format!(
            "# Source to use this Flux build outside fourgate.\nexport PATH='{}':\"$PATH\"\nexport FLUX_SYSROOT='{}'\n",
            output.join("bin").display(),
            home.join(".flux").display()
        ),
    )?;
    println!("{}", identity.summary());
    if args.source_only {
        println!("{}", src.display());
        return Ok(0);
    }
    fs::create_dir(&home)?;
    // `cargo xtask install` writes to ~/.flux and `cargo install`'s root. Point
    // both into the build directory, keeping the caller's toolchains.
    let user_home = PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?);
    let cargo_home = env::var_os("CARGO_HOME").unwrap_or_else(|| user_home.join(".cargo").into());
    let rustup_home =
        env::var_os("RUSTUP_HOME").unwrap_or_else(|| user_home.join(".rustup").into());
    let code = record(Record {
        repo: src,
        output: output.join("install"),
        command: ["cargo", "xtask", "install"].map(String::from).to_vec(),
        env: vec![
            ("HOME".into(), home.clone().into()),
            ("CARGO_INSTALL_ROOT".into(), output.clone().into()),
            ("CARGO_HOME".into(), cargo_home),
            ("RUSTUP_HOME".into(), rustup_home),
        ],
        flux_identity: Some(serde_json::to_value(&identity)?),
    })?;
    if code != 0 {
        return Err(format!(
            "Flux install failed (exit {code}); see {}/install/stderr.log",
            output.display()
        )
        .into());
    }
    Ok(0)
}

/// Load a build for `fourgate flux --flux-build`: its identity and environment.
pub fn load(build: &Path) -> Result<(FluxIdentity, Vec<(String, std::ffi::OsString)>), String> {
    let build = fs::canonicalize(build).map_err(|e| format!("{}: {e}", build.display()))?;
    let identity: FluxIdentity = serde_json::from_slice(
        &fs::read(build.join("flux-identity.json"))
            .map_err(|e| format!("{}/flux-identity.json: {e}", build.display()))?,
    )
    .map_err(|e| format!("{}/flux-identity.json: {e}", build.display()))?;
    let bin = build.join("bin");
    if !bin.join("cargo-flux").is_file() {
        return Err(format!(
            "{} has no installed cargo-flux; was it built with --source-only?",
            build.display()
        ));
    }
    let mut path = vec![bin];
    path.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    let path = env::join_paths(path).map_err(|e| e.to_string())?;
    Ok((
        identity,
        vec![
            ("PATH".into(), path),
            ("FLUX_SYSROOT".into(), build.join("home/.flux").into()),
        ],
    ))
}
