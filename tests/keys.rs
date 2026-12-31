use std::process::{Command, Output};

fn validate(metadata: &str, prelude: Option<&str>) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("masterlist.yaml");
    std::fs::write(&path, metadata).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_metadata_validator"));
    command.arg(path);
    if let Some(prelude) = prelude {
        let path = dir.path().join("prelude.yaml");
        std::fs::write(&path, prelude).unwrap();
        command.arg(path);
    }
    command.output().unwrap()
}

#[test]
fn warns_only_under_recognised_metadata_keys() {
    let output = validate(
        "
common:
  - {custom: allowed}
plugins:
  - name: Example.esp
    afetr: [Example.esm]
    req:
      - {name: Required.esm, detail: [{lang: en, text: Note, language: en}]}
    tag: [Names]
",
        None,
    );
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("SUCCESS!"));
    let warnings = String::from_utf8(output.stderr).unwrap();
    assert_eq!(warnings.lines().count(), 2, "{warnings}");
    assert!(warnings.contains(r#""afetr" at plugins[0]"#));
    assert!(warnings.contains(r#""language" at plugins[0].req[0].detail[0]"#));
}

#[test]
fn checks_merged_keys_from_the_supplied_prelude() {
    let output = validate(
        "
prelude:
  - &file {name: Old.esm, old_key: ignored}
plugins:
  - name: Example.esp
    after:
      - <<: *file
        display: File
",
        Some("- &file {name: New.esm, diplay: File}"),
    );
    assert!(output.status.success(), "{output:?}");
    let warnings = String::from_utf8(output.stderr).unwrap();
    assert_eq!(warnings.lines().count(), 1, "{warnings}");
    assert!(warnings.contains(r#""diplay" at plugins[0].after[0]"#));
}

#[test]
fn ignores_shadowed_fields_and_scalar_shorthand() {
    let output = validate(
        "
common:
  - &defaults {name: Example.esp, msg: [{type: say, content: Hi, typo: unused}]}
  - &tags {tag: [Names, Relev]}
plugins:
  - <<: [*defaults, *tags]
    msg: [{type: say, content: Hello}]
    after: [Required.esm]
",
        None,
    );
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn metadata_errors_still_fail_validation() {
    let output = validate("plugins: [{nmae: Example.esp}]", None);
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("SUCCESS!"));
}
