use crate::{bottles::install::PreparedInstall, config::Config, logging};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn worker(mode: &str, config: &Config, input: &Path, workspace: &Path) -> Result<()> {
    match mode {
        "prepare" => {
            let installs = crate::pipeline::prepare(input, config, workspace)?;
            fs::write(
                workspace.join("prepared.json"),
                serde_json::to_vec(&installs)?,
            )?;
        }
        "finish" => {
            let installs: Vec<PreparedInstall> =
                serde_json::from_slice(&fs::read(workspace.join("prepared.json"))?)?;
            for install in installs {
                install.finish().context("Shortcut/library stage failed")?;
            }
        }
        _ => bail!("Unknown worker mode"),
    }
    Ok(())
}

fn invoke(
    mode: &str,
    config: &Path,
    input: &Path,
    workspace: &Path,
    timeout: Duration,
    reservations: &Path,
) -> Result<()> {
    let log = fs::File::create(workspace.join(format!("{mode}.log")))?;
    let mut child = Command::new(std::env::current_exe()?)
        .args(["--config"])
        .arg(config)
        .arg("--worker")
        .arg(mode)
        .arg("--workspace")
        .arg(workspace)
        .arg(input)
        .env("RUSTYBOTTLES_RESERVATIONS", reservations)
        // Workers write to files, but their logs are replayed on the parent's stderr.
        .env(
            "RUST_LOG_STYLE",
            if logging::color_enabled() {
                "always"
            } else {
                "never"
            },
        )
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .spawn()?;
    wait_for_worker(&mut child, workspace, mode, timeout)
}

fn wait_for_worker(
    child: &mut std::process::Child,
    workspace: &Path,
    mode: &str,
    timeout: Duration,
) -> Result<()> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = fs::read_to_string(workspace.join(format!("{mode}.log")))?;
                if !status.success() {
                    bail!("{mode} failed ({status})\n{output}");
                }
                if !output.trim().is_empty() {
                    eprintln!("{output}");
                }
                return Ok(());
            }
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(20)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                if let Err(error) = result {
                    return Err(error.into());
                }
                bail!("Install timed out; source preserved");
            }
        }
    }
}

pub fn run(inputs: Vec<PathBuf>, config_path: &Path, config: &Config) -> Result<()> {
    log::info!(
        "Concurrency: up to {} parallel installs",
        config.app.parallel_installs
    );
    fs::create_dir_all(&config.app.workdir)?;
    let reservations = tempfile::tempdir_in(&config.app.workdir)?;
    let timeout = Duration::from_secs(config.app.install_timeout_secs.get());
    let mut prepared = Vec::new();
    let mut failed = 0;
    // Bound running processes and keep each workspace alive until registration finishes.
    for chunk in inputs.chunks(config.app.parallel_installs.get()) {
        let results = thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|input| {
                    let reservations = reservations.path();
                    scope.spawn(move || -> Result<_> {
                        let workspace = tempfile::tempdir_in(&config.app.workdir)?;
                        eprintln!("\nPreparing {}\n", input.display());
                        let start = Instant::now();
                        let result = invoke(
                            "prepare",
                            config_path,
                            input,
                            workspace.path(),
                            timeout,
                            reservations,
                        );
                        Ok((
                            input.clone(),
                            workspace,
                            timeout.saturating_sub(start.elapsed()),
                            result,
                        ))
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err(anyhow::anyhow!("Install worker panicked")))
                })
                .collect::<Vec<_>>()
        });
        for result in results {
            match result {
                Ok((input, workspace, remaining, Ok(()))) => {
                    prepared.push((input, workspace, remaining))
                }
                Ok((input, workspace, _, Err(error))) => {
                    failed += 1;
                    eprintln!("\nFAILED {}\n  {error:#}\n", input.display());
                    if !config.app.cleanup_workdir {
                        let _ = workspace.keep();
                    }
                }
                Err(error) => {
                    failed += 1;
                    eprintln!("\nFAILED: {error:#}\n");
                }
            }
        }
    }
    let mut succeeded = 0;
    for (input, workspace, remaining) in prepared {
        eprintln!("\nRegistering {}\n", input.display());
        let result = if remaining.is_zero() {
            Err(anyhow::anyhow!("Install timed out"))
        } else {
            invoke(
                "finish",
                config_path,
                &input,
                workspace.path(),
                remaining,
                reservations.path(),
            )
        };
        match result {
            Ok(()) => {
                succeeded += 1;
                if config.app.delete_original
                    && let Err(error) = fs::remove_file(&input)
                {
                    failed += 1;
                    eprintln!(
                        "Installed {}, but source cleanup failed: {error}",
                        input.display()
                    );
                }
                eprintln!("SUCCESS {}\n", input.display());
            }
            Err(error) => {
                failed += 1;
                eprintln!("FAILED {}\n  {error:#}\n", input.display());
            }
        }
        if !config.app.cleanup_workdir {
            let _ = workspace.keep();
        }
    }
    eprintln!("\nCompleted: {succeeded} succeeded, {failed} failed\n");
    if failed > 0 {
        bail!("{failed} installation(s) failed; their sources were preserved");
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn timeout_kills_and_reaps_worker() {
        let workspace = tempfile::tempdir().unwrap();
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let start = Instant::now();
        let result = wait_for_worker(
            &mut child,
            workspace.path(),
            "prepare",
            Duration::from_millis(40),
        );
        assert!(result.unwrap_err().to_string().contains("timed out"));
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(child.try_wait().unwrap().is_some());
    }
}
