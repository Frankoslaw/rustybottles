use anyhow::Result;
use chrono::Local;

use super::{MetadataContext, MetadataValue};

/// Render metadata placeholders and the current date; leave unknown fields intact.
pub fn run(context: &mut MetadataContext, template: &str) -> Result<()> {
    let mut rendered = String::new();
    let mut remaining = template;

    while let Some(start) = remaining.find('{') {
        let (prefix, rest) = remaining.split_at(start);
        rendered.push_str(prefix);
        let Some(end) = rest.find('}') else {
            rendered.push_str(rest);
            remaining = "";
            break;
        };
        let key = &rest[1..end];
        if key == "date" {
            rendered.push_str(&Local::now().format("%d.%m.%Y").to_string());
        } else if let Some(MetadataValue::Text(value)) = context.values.get(key) {
            rendered.push_str(value);
        } else {
            rendered.push_str(&rest[..=end]);
        }
        remaining = &rest[end + 1..];
    }

    rendered.push_str(remaining);
    context
        .values
        .insert("name".into(), MetadataValue::Text(rendered));
    Ok(())
}
