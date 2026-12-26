//! Bottles integration for an already-installed game.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use chrono::Local;
use serde_yaml::{Mapping, Value};
use uuid::Uuid;

use crate::config::BottlesSettings;
use crate::metadata::{MetadataContext, MetadataValue, icon::IconSource};

/// Select a bottle independently from executable selection.
pub fn select_bottle(
    settings: &BottlesSettings,
    mode: &crate::BottleSelectionMode,
    selector: &mut dyn crate::ExecutableSelector,
    preview: Option<(&Path, &Path)>,
) -> Result<String> {
    let selected = match mode {
        crate::BottleSelectionMode::Auto => {
            ensure!(
                !settings.bottle.is_empty(),
                "no bottle configured for automatic selection"
            );
            Ok(settings.bottle.clone())
        }
        crate::BottleSelectionMode::Exact(name) => Ok(name.clone()),
        crate::BottleSelectionMode::Ask => {
            let mut bottles = fs::read_dir(&settings.root)
                .with_context(|| format!("cannot list bottles in {}", settings.root.display()))?
                .map(|entry| {
                    let entry = entry?;
                    if entry.file_type()?.is_dir() {
                        Ok(entry.file_name().into_string().ok())
                    } else {
                        Ok(None)
                    }
                })
                .collect::<std::io::Result<Vec<_>>>()?
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            bottles.sort();
            ensure!(
                !bottles.is_empty(),
                "no bottles found in {}",
                settings.root.display()
            );
            let index = if bottles.len() == 1 {
                0
            } else {
                if let Some((root, executable)) = preview {
                    selector.preview_executable(root, executable)?;
                }
                selector.select_bottle(&bottles)?
            };
            bottles
                .get(index)
                .cloned()
                .context("bottle selector returned an invalid index")
        }
    }?;
    ensure!(
        matches!(
            Path::new(&selected).components().next(),
            Some(Component::Normal(_))
        ) && Path::new(&selected).components().count() == 1,
        "invalid bottle name"
    );
    ensure!(
        settings.root.join(&selected).is_dir(),
        "bottle does not exist: {selected}"
    );
    Ok(selected)
}

/// Resolve the installation root inside an existing bottle.
pub fn destination(settings: &BottlesSettings, game_folder: &str) -> Result<PathBuf> {
    ensure!(
        Path::new(&settings.bottle).components().count() == 1
            && matches!(
                Path::new(&settings.bottle).components().next(),
                Some(Component::Normal(_))
            ),
        "invalid bottle name"
    );
    ensure!(
        Path::new(game_folder).components().count() == 1
            && matches!(
                Path::new(game_folder).components().next(),
                Some(Component::Normal(_))
            ),
        "invalid game folder name"
    );
    let relative = settings
        .install_path
        .as_ref()
        .context("bottles.install_path is required")?;
    ensure!(
        relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir)),
        "bottles.install_path must be relative to the bottle"
    );

    let bottle = fs::canonicalize(settings.root.join(&settings.bottle))
        .with_context(|| format!("cannot find bottle {}", settings.bottle))?;
    ensure!(bottle.is_dir(), "bottle path is not a directory");
    let parent = bottle.join(relative);
    fs::create_dir_all(&parent).with_context(|| format!("cannot create {}", parent.display()))?;
    let parent = fs::canonicalize(parent)?;
    ensure!(
        parent.starts_with(&bottle),
        "installation path escapes the bottle"
    );
    Ok(parent.join(game_folder))
}

/// Register an installed executable in Bottles metadata.
pub fn register(
    settings: &BottlesSettings,
    metadata: &MetadataContext,
    executable: &Path,
) -> Result<()> {
    if !settings.shortcut_entry && !settings.library_entry {
        return Ok(());
    }
    let name = match metadata.values.get("name") {
        Some(MetadataValue::Text(name)) if !name.is_empty() => name,
        _ => bail!("name metadata is required for Bottles registration"),
    };
    let bottle = settings.root.join(&settings.bottle);
    let folder = executable.parent().context("executable has no parent")?;
    let filename = executable
        .file_name()
        .and_then(|value| value.to_str())
        .context("executable name is not valid UTF-8")?;

    let mut updates = Vec::new();
    if settings.shortcut_entry {
        let path = bottle.join("bottle.yml");
        let mut document = load(&path)?;
        let map = document
            .as_mapping_mut()
            .and_then(|value| value.get_mut("External_Programs"))
            .and_then(Value::as_mapping_mut)
            .context("bottle.yml is missing External_Programs map")?;
        let existing: Vec<_> = map
            .iter()
            .filter_map(|(key, value)| {
                let item = value.as_mapping()?;
                let same_path = item.get("path").and_then(Value::as_str)
                    == Some(executable.to_string_lossy().as_ref());
                let same_folder = item.get("folder").and_then(Value::as_str)
                    == Some(folder.to_string_lossy().as_ref());
                (same_path || same_folder).then(|| key.clone())
            })
            .collect();
        ensure!(
            settings.force || existing.is_empty(),
            "Bottles shortcut already exists for {}",
            executable.display()
        );
        for key in existing {
            map.remove(&key);
        }
        let id = Uuid::new_v4().to_string();
        let entry = Mapping::from_iter([
            (Value::from("executable"), Value::from(filename)),
            (
                Value::from("folder"),
                Value::from(folder.to_string_lossy().into_owned()),
            ),
            (
                Value::from("icon"),
                Value::from("com.usebottles.bottles-program"),
            ),
            (Value::from("id"), Value::from(id.clone())),
            (Value::from("name"), Value::from(name.clone())),
            (
                Value::from("path"),
                Value::from(executable.to_string_lossy().into_owned()),
            ),
        ]);
        map.insert(Value::from(id), Value::Mapping(entry));
        updates.push((path, serialize_bottle(&mut document)?));
    }

    if settings.library_entry {
        ensure!(
            Path::new(name).components().count() == 1
                && matches!(
                    Path::new(name).components().next(),
                    Some(Component::Normal(_))
                ),
            "library name cannot contain path separators"
        );
        let path = settings
            .root
            .parent()
            .context("Bottles root has no parent")?
            .join("library.yml");
        let mut document = if path.exists() {
            load(&path)?
        } else {
            Value::Mapping(Mapping::new())
        };
        let map = document
            .as_mapping_mut()
            .context("library.yml must contain a mapping")?;
        let existing: Vec<_> = map
            .iter()
            .filter_map(|(key, value)| {
                let entry = value.as_mapping()?;
                let bottle_info = entry.get("bottle")?.as_mapping()?;
                (entry.get("name").and_then(Value::as_str) == Some(name.as_str())
                    && bottle_info.get("path").and_then(Value::as_str)
                        == Some(settings.bottle.as_str()))
                .then(|| key.clone())
            })
            .collect();
        ensure!(
            settings.force || existing.is_empty(),
            "Bottles library entry already exists: {name}"
        );
        for key in existing {
            map.remove(&key);
        }
        let key = Uuid::new_v4().to_string();
        let id = Uuid::new_v4().to_string();
        let icon = bottle.join("icons").join(format!("{name}.png"));
        let bottle_info = Mapping::from_iter([
            (Value::from("name"), Value::from(settings.bottle.clone())),
            (Value::from("path"), Value::from(settings.bottle.clone())),
        ]);
        let entry = Mapping::from_iter([
            (Value::from("bottle"), Value::Mapping(bottle_info)),
            (
                Value::from("icon"),
                Value::from(icon.to_string_lossy().into_owned()),
            ),
            (Value::from("id"), Value::from(id)),
            (Value::from("name"), Value::from(name.clone())),
            (Value::from("thumbnail"), Value::Null),
        ]);
        map.insert(Value::from(key), Value::Mapping(entry));
        updates.push((path, serde_yaml::to_string(&document)?));
        if let Some(MetadataValue::IconSource(source)) = metadata.values.get("icon_source")
            && let Err(error) = create_icon(source, metadata.root(), &icon)
        {
            eprintln!("Warning: could not create Bottles library icon: {error:#}");
        }
    }

    for (path, yaml) in updates {
        save(&path, &yaml).with_context(|| {
            format!(
                "Bottles registration may be partial; failed to update {}",
                path.display()
            )
        })?;
    }
    Ok(())
}

fn load(path: &Path) -> Result<Value> {
    let content =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    serde_yaml::from_str(&content).with_context(|| format!("cannot parse {}", path.display()))
}

fn save(path: &Path, yaml: &str) -> Result<()> {
    let parent = path.parent().context("metadata path has no parent")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(yaml.as_bytes())?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn serialize_bottle(document: &mut Value) -> Result<String> {
    let map = document
        .as_mapping_mut()
        .context("bottle.yml must contain a mapping")?;
    if let Some(creation) = map.get("Creation_Date") {
        let value = creation
            .as_str()
            .context("Creation_Date must be a string")?;
        ensure!(
            !value.chars().any(char::is_control),
            "Creation_Date contains control characters"
        );
    }
    map.insert(
        Value::from("Update_Date"),
        Value::from(Local::now().format("%Y-%m-%d %H:%M:%S%.6f").to_string()),
    );

    let yaml = serde_yaml::to_string(&document)?;
    let map = document
        .as_mapping()
        .context("bottle.yml must contain a mapping")?;
    let mut result = String::new();
    for line in yaml.lines() {
        let date = ["Creation_Date", "Update_Date"].into_iter().find(|field| {
            line.strip_prefix(field)
                .is_some_and(|rest| rest.starts_with(':'))
        });
        if let Some(field) = date {
            let value = map
                .get(field)
                .and_then(Value::as_str)
                .context("invalid bottle date")?;
            result.push_str(&format!("{field}: '{}'\n", value.replace('\'', "''")));
        } else {
            result.push_str(line);
            result.push('\n');
        }
    }
    Ok(result)
}

fn create_icon(source: &IconSource, root: &Path, destination: &Path) -> Result<()> {
    let parent = destination.parent().context("icon path has no parent")?;
    fs::create_dir_all(parent)?;
    match source {
        IconSource::PackageIcon(path) => {
            fs::copy(root.join(path), destination)?;
        }
        IconSource::Executable(path) => {
            let temp = tempfile::tempdir()?;
            let status = Command::new("wrestool")
                .args(["--extract", "--type=14", "--output"])
                .arg(temp.path())
                .arg(root.join(path))
                .status()
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        anyhow::anyhow!("wrestool is not installed or not on PATH; executable icon extraction is unavailable")
                    } else {
                        anyhow::Error::new(error).context("cannot run wrestool")
                    }
                })?;
            ensure!(status.success(), "wrestool failed to extract icon");

            let mut icons = fs::read_dir(temp.path())?
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| {
                    path.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("ico"))
                })
                .collect::<Vec<_>>();
            icons.sort();
            let ico = icons.first().context("no executable icon found")?;

            let status = Command::new("icotool")
                .args(["--extract", "--index=1", "--output"])
                .arg(destination)
                .arg(ico)
                .status()
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        anyhow::anyhow!("icotool is not installed or not on PATH; executable icon conversion is unavailable")
                    } else {
                        anyhow::Error::new(error).context("cannot run icotool")
                    }
                })?;
            ensure!(
                status.success() && destination.is_file(),
                "icotool failed to convert icon"
            );
        }
    }
    Ok(())
}
