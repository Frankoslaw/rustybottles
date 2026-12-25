use std::fs;
use std::path::PathBuf;
use std::process::Command;

use rustybottles::{ExecutableSelector, ExtractionBackend, InstallRequest, install_game};

struct Selector;
impl ExecutableSelector for Selector {
    fn select(&mut self, _: &[PathBuf]) -> anyhow::Result<Vec<usize>> {
        anyhow::bail!("selection should not be needed")
    }
}

#[test]
fn extracts_encrypted_zip_and_sevenzip_with_available_backends() {
    if Command::new("7z").arg("-h").output().is_err() {
        eprintln!("skipping archive fixture generation: 7z is unavailable");
        return;
    }

    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("game.exe");
    fs::write(&input, "fixture").unwrap();

    for format in ["zip", "7z"] {
        let archive = temp.path().join(format!("game.{format}"));
        let mut command = Command::new("7z");
        command.args(["a", "-y", "-pfixture"]);
        if format == "zip" {
            command.arg("-mem=AES256");
        }
        let output = command.arg(&archive).arg(&input).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        let backends = [
            ExtractionBackend::Command,
            #[cfg(feature = "builtin-unpacking")]
            ExtractionBackend::Builtin,
        ];
        for (index, backend) in backends.into_iter().enumerate() {
            let mut request = InstallRequest::new(
                archive.clone(),
                temp.path().join(format!("{format}-{index}")),
            );
            request.backend = backend;
            request.shallow = false;
            request.extraction.password = Some("fixture".into());

            let result = install_game(&request, &mut Selector).unwrap();
            assert_eq!(
                fs::read_to_string(result.installations[0].root.join("game.exe")).unwrap(),
                "fixture"
            );
        }
    }
}
