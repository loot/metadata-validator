use std::{fs, path::Path};

use saphyr::{LoadableYamlNode, Mapping, Yaml};

pub fn check(masterlist: &Path, prelude: Option<&Path>) -> anyhow::Result<()> {
    let mut text = fs::read_to_string(masterlist)?;
    if let Some(path) = prelude {
        text = substitute_prelude(&text, &fs::read_to_string(path)?);
    }

    for document in Yaml::load_from_str(&text)? {
        check_mapping(document, Object::Document, "");
    }
    Ok(())
}

// libloot substitutes the top-level prelude block before resolving aliases.
// A separate parse of the prelude would lose anchors referenced by the masterlist.
fn substitute_prelude(masterlist: &str, prelude: &str) -> String {
    let mut lines = masterlist.split_inclusive('\n');
    let mut output = String::new();
    while let Some(line) = lines.next() {
        if line.starts_with("prelude:") {
            output.push_str("prelude:\n");
            for line in prelude.lines() {
                output.push_str("  ");
                output.push_str(line);
                output.push('\n');
            }
            output.extend(lines.skip_while(|line| line.starts_with([' ', '#', '\r', '\n'])));
            break;
        }
        output.push_str(line);
    }
    output
}

// Check the effective keys: explicit entries take precedence, followed by
// merged mappings in order. Don't diagnose fields in shadowed values.
fn merged_mapping(node: Yaml<'_>) -> Option<Mapping<'_>> {
    let Yaml::Mapping(mut mapping) = node else {
        return None;
    };

    if let Some(merge) = mapping.remove(&Yaml::value_from_str("<<")) {
        let sources = match merge {
            Yaml::Sequence(items) => items,
            item => vec![item],
        };
        for source in sources.into_iter().filter_map(merged_mapping) {
            for (key, value) in source {
                mapping.entry(key).or_insert(value);
            }
        }
    }
    Some(mapping)
}

#[derive(Clone, Copy)]
enum Object {
    Document,
    Group,
    Plugin,
    File,
    Message,
    Translation,
    Tag,
    CleaningData,
    Location,
}

fn check_mapping(node: Yaml<'_>, object: Object, path: &str) {
    use Object::*;

    let Some(mapping) = merged_mapping(node) else {
        // Several metadata types also accept a scalar shorthand.
        return;
    };

    for (key, value) in mapping {
        let key = key.as_str().unwrap_or("<non-string>");
        // Only descend into fields containing metadata objects. libloot checks
        // required keys, types and values, but discards unrecognised keys.
        let child = match (object, key) {
            (Document, "groups") => Group,
            (Document, "plugins") => Plugin,
            (Document, "globals") | (Plugin, "msg") => Message,
            (Plugin, "after" | "req" | "inc") => File,
            (Plugin, "tag") => Tag,
            (Plugin, "dirty" | "clean") => CleaningData,
            (Plugin, "url") => Location,
            (Message, "content") | (File | CleaningData, "detail") => Translation,
            (Document, _)
            | (Group, "name" | "description" | "after")
            | (Plugin, "name" | "group")
            | (File, "name" | "display" | "condition" | "constraint")
            | (Message, "type" | "condition" | "subs")
            | (Translation, "lang" | "text")
            | (Tag, "name" | "condition")
            | (CleaningData, "crc" | "util" | "itm" | "udr" | "nav" | "condition")
            | (Location, "link" | "name") => continue,
            _ => {
                eprintln!("Warning: unrecognised key {key:?} at {path}");
                continue;
            }
        };

        if let Yaml::Sequence(items) = value {
            let separator = if path.is_empty() { "" } else { "." };
            for (index, item) in items.into_iter().enumerate() {
                check_mapping(item, child, &format!("{path}{separator}{key}[{index}]"));
            }
        }
    }
}
