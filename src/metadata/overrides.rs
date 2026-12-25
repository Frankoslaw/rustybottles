use anyhow::{Result, bail};

use super::{MetadataContext, MetadataValue};

/// Apply overrides for detected labels in sorted order, as in the original installer.
pub fn run(context: &mut MetadataContext) -> Result<()> {
    let labels = match context.values.get("engines") {
        Some(MetadataValue::TextList(labels)) => labels.clone(),
        Some(_) => bail!("engines metadata must be a list"),
        None => return Ok(()),
    };
    let Some(settings) = &mut context.bottles else {
        return Ok(());
    };
    let mut labels = labels;
    labels.sort();
    labels.dedup();

    for label in labels {
        let Some(overrides) = context
            .overrides
            .get(&label)
            .and_then(|rule| rule.bottles.as_ref())
        else {
            continue;
        };
        apply(settings, overrides);
    }
    Ok(())
}

/// Apply explicit options after engine overrides.
pub fn apply(
    settings: &mut crate::config::BottlesSettings,
    overrides: &crate::config::BottlesSettingsOverride,
) {
    if let Some(value) = &overrides.root {
        settings.root = value.clone();
    }
    if let Some(value) = &overrides.bottle {
        settings.bottle = value.clone();
    }
    if let Some(value) = &overrides.install_path {
        settings.install_path = Some(value.clone());
    }
    if let Some(value) = overrides.shortcut_entry {
        settings.shortcut_entry = value;
    }
    if let Some(value) = overrides.library_entry {
        settings.library_entry = value;
    }
    if let Some(value) = overrides.force {
        settings.force = value;
    }
    if let Some(value) = overrides.rpgmaker_quirks {
        settings.rpgmaker_quirks = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use std::path::PathBuf;

    #[test]
    fn matching_overrides_apply_in_label_order_and_leave_other_fields() {
        let config: Config = toml::from_str(
            r#"
[bottles]
root = "/tmp/bottles"
bottle = "base"
install_path = "drive_c/games"
[overrides.alpha]
search_files = ["a"]
[overrides.alpha.bottles]
bottle = "first"
shortcut_entry = false
[overrides.zeta]
search_files = ["z"]
[overrides.zeta.bottles]
bottle = "last"
"#,
        )
        .unwrap();
        let mut context = MetadataContext::new(PathBuf::from("/tmp"));
        context.bottles = config.bottles;
        context.overrides = config.overrides;
        context.values.insert(
            "engines".into(),
            MetadataValue::TextList(vec!["zeta".into(), "alpha".into()]),
        );

        run(&mut context).unwrap();
        let settings = context.bottles.unwrap();
        assert_eq!(settings.bottle, "last");
        assert!(!settings.shortcut_entry);
        assert_eq!(settings.install_path, Some(PathBuf::from("drive_c/games")));
    }
}
