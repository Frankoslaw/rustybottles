use std::fs;
use std::path::{Component, PathBuf};

use anyhow::{Context, Result, ensure};

use super::{MetadataContext, MetadataValue};

/// Icon information for a later integration. Paths are relative to the metadata root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconSource {
    PackageIcon(PathBuf),
    Executable(PathBuf),
}

/// Prefer an RPG Maker package icon and otherwise use the selected executable.
pub fn run(context: &mut MetadataContext) -> Result<()> {
    run_with_quirks(context, true)
}

pub fn run_with_quirks(context: &mut MetadataContext, rpgmaker_quirks: bool) -> Result<()> {
    let executable = match context.values.get("executable") {
        Some(MetadataValue::Path(path)) => path,
        Some(_) => anyhow::bail!("executable metadata must be a path"),
        None => {
            context.values.remove("icon_source");
            return Ok(());
        }
    };
    ensure!(
        executable
            .components()
            .all(|part| matches!(part, Component::Normal(_))),
        "invalid executable path"
    );
    let executable_file = context.root().join(executable);
    ensure!(
        executable_file.is_file(),
        "selected executable does not exist: {}",
        executable.display()
    );

    let folder = executable.parent().context("executable has no parent")?;
    let package_file = context.root().join(folder).join("package.json");
    let package_icon = rpgmaker_quirks
        .then(|| fs::read_to_string(package_file).ok())
        .flatten()
        .and_then(|data| serde_json::from_str::<serde_json::Value>(&data).ok())
        .filter(|package| {
            package.get("main").and_then(|value| value.as_str()) == Some("www/index.html")
        })
        .and_then(|package| {
            package
                .get("window")?
                .get("icon")?
                .as_str()
                .filter(|icon| !icon.is_empty())
                .map(str::to_owned)
        })
        .map(PathBuf::from)
        .filter(|path| {
            path.components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        })
        .map(|path| folder.join(path));

    let source = package_icon
        .map(IconSource::PackageIcon)
        .unwrap_or_else(|| IconSource::Executable(executable.clone()));
    context
        .values
        .insert("icon_source".into(), MetadataValue::IconSource(source));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_package_icon_and_falls_back_to_executable() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("game")).unwrap();
        fs::write(dir.path().join("game/Game.exe"), "exe").unwrap();
        fs::write(
            dir.path().join("game/package.json"),
            r#"{"main":"www/index.html","window":{"icon":"www/icon.png"}}"#,
        )
        .unwrap();
        let mut context = MetadataContext::new(dir.path().to_path_buf());
        context.values.insert(
            "executable".into(),
            MetadataValue::Path("game/Game.exe".into()),
        );

        run(&mut context).unwrap();
        assert_eq!(
            context.values.get("icon_source"),
            Some(&MetadataValue::IconSource(IconSource::PackageIcon(
                "game/www/icon.png".into()
            )))
        );

        fs::write(dir.path().join("game/package.json"), "{}").unwrap();
        run(&mut context).unwrap();
        assert_eq!(
            context.values.get("icon_source"),
            Some(&MetadataValue::IconSource(IconSource::Executable(
                "game/Game.exe".into()
            )))
        );
    }
}
