#![cfg(test)]

use super::{
    load_custom_visual_shells_from_root, prepare_custom_visual_shells_directory_at,
    CUSTOM_THEME_MANIFEST_FILE_NAME,
};
use std::fs;
use std::path::Path;

fn valid_manifest(id: &str, base: &str) -> String {
    format!(
        r##"{{
  "schemaVersion": 1,
  "id": "{id}",
  "name": "Theme {id}",
  "author": "Tester",
  "description": "A compact test theme.",
  "base": "{base}",
  "tokens": {{
    "text": "#F8EDF8",
    "textMuted": "#BBA9C5",
    "accent": "#F078B8",
    "accentStrong": "#65D2DF",
    "pageBackground": "#151321",
    "surface": "#211C31",
    "surfaceSoft": "#2D2640",
    "surfaceInset": "#191624",
    "borderSoft": "#4B315F",
    "borderStrong": "#76558B",
    "focus": "#65D2DF",
    "success": "#65C58A",
    "warning": "#E0A64A",
    "danger": "#E46388",
    "radiusXs": 2,
    "radiusSm": 4,
    "radiusMd": 6,
    "radiusLg": 8,
    "radiusNav": 10,
    "shadow": {{
      "x": 3,
      "y": 3,
      "blur": 0,
      "spread": 0,
      "color": "#0B0911"
    }}
  }}
}}"##
    )
}

fn write_theme(root: &Path, folder_name: &str, manifest: &str) {
    let theme_dir = root.join(folder_name);
    fs::create_dir_all(&theme_dir).expect("expected theme dir to be creatable");
    fs::write(theme_dir.join(CUSTOM_THEME_MANIFEST_FILE_NAME), manifest)
        .expect("expected theme manifest to be writable");
}

fn load_errors(root: &Path) -> Vec<String> {
    load_custom_visual_shells_from_root(root)
        .expect("expected scan to complete")
        .errors
        .into_iter()
        .map(|error| error.message)
        .collect()
}

#[test]
fn loads_valid_manifest_with_mapped_variables() {
    let root = crate::test_support::unique_temp_dir("custom-theme-valid");
    write_theme(
        &root,
        "rose-terminal",
        &valid_manifest("rose-terminal", "pixel-dark"),
    );

    let result = load_custom_visual_shells_from_root(&root).expect("expected custom themes");

    assert!(result.errors.is_empty());
    assert_eq!(result.themes.len(), 1);
    let theme = &result.themes[0];
    assert_eq!(theme.id, "rose-terminal");
    assert_eq!(theme.runtime_id, "custom:rose-terminal");
    assert_eq!(theme.name, "Theme rose-terminal");
    assert_eq!(theme.base, "pixel-dark");
    assert_eq!(
        theme
            .token_variables
            .get("--shell-text")
            .map(String::as_str),
        Some("#F8EDF8")
    );
    assert_eq!(
        theme
            .token_variables
            .get("--shell-chart-primary")
            .map(String::as_str),
        Some("#F078B8")
    );
    assert_eq!(
        theme
            .token_variables
            .get("--shell-shadow-strong")
            .map(String::as_str),
        Some("3px 3px 0px 0px #0B0911")
    );

    crate::test_support::cleanup_dir(&root);
}

#[test]
fn reports_invalid_json_without_blocking_scan() {
    let root = crate::test_support::unique_temp_dir("custom-theme-invalid-json");
    write_theme(&root, "broken", "{not-json");

    let errors = load_errors(&root);

    assert!(errors.iter().any(|error| error.contains("invalid JSON")));
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn rejects_invalid_id() {
    let root = crate::test_support::unique_temp_dir("custom-theme-invalid-id");
    write_theme(&root, "bad-id", &valid_manifest("bad--id", "system"));

    let errors = load_errors(&root);

    assert!(errors
        .iter()
        .any(|error| error.contains("id must not contain '--'")));
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn rejects_folder_and_id_mismatch() {
    let root = crate::test_support::unique_temp_dir("custom-theme-id-mismatch");
    write_theme(&root, "folder-id", &valid_manifest("manifest-id", "system"));

    let errors = load_errors(&root);

    assert!(errors
        .iter()
        .any(|error| error.contains("folder name must match manifest id")));
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn rejects_built_in_id_collision() {
    let root = crate::test_support::unique_temp_dir("custom-theme-built-in");
    write_theme(&root, "pixel-dark", &valid_manifest("pixel-dark", "system"));

    let errors = load_errors(&root);

    assert!(errors
        .iter()
        .any(|error| error.contains("conflicts with a built-in visual shell")));
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn rejects_unknown_token() {
    let root = crate::test_support::unique_temp_dir("custom-theme-unknown-token");
    write_theme(
        &root,
        "unknown-token",
        r##"{
  "schemaVersion": 1,
  "id": "unknown-token",
  "name": "Unknown Token",
  "base": "system",
  "tokens": {
    "accent": "#F078B8",
    "madeUp": "#FFFFFF"
  }
}"##,
    );

    let errors = load_errors(&root);

    assert!(errors
        .iter()
        .any(|error| error.contains("unknown field `madeUp`")));
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn rejects_invalid_typed_value() {
    let root = crate::test_support::unique_temp_dir("custom-theme-invalid-value");
    write_theme(
        &root,
        "invalid-value",
        r##"{
  "schemaVersion": 1,
  "id": "invalid-value",
  "name": "Invalid Value",
  "base": "system",
  "tokens": {
    "radiusMd": 33
  }
}"##,
    );

    let errors = load_errors(&root);

    assert!(errors
        .iter()
        .any(|error| error.contains("radiusMd must be an integer from 0 to 32")));
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn rejects_oversize_manifest() {
    let root = crate::test_support::unique_temp_dir("custom-theme-oversize");
    let theme_dir = root.join("oversize");
    fs::create_dir_all(&theme_dir).expect("expected theme dir");
    fs::write(
        theme_dir.join(CUSTOM_THEME_MANIFEST_FILE_NAME),
        " ".repeat(65 * 1024),
    )
    .expect("expected oversized manifest");

    let errors = load_errors(&root);

    assert!(errors.iter().any(|error| error.contains("must be at most")));
    crate::test_support::cleanup_dir(&root);
}

#[cfg(unix)]
#[test]
fn rejects_symlink_theme_folder() {
    use std::os::unix::fs::symlink;

    let root = crate::test_support::unique_temp_dir("custom-theme-symlink-root");
    let target = crate::test_support::unique_temp_dir("custom-theme-symlink-target");
    symlink(&target, root.join("linked-theme")).expect("expected symlink");

    let result = load_custom_visual_shells_from_root(&root).expect("expected scan");

    assert!(result.themes.is_empty());
    assert!(result
        .errors
        .iter()
        .any(|error| error.message.contains("must not be a symlink")));
    crate::test_support::cleanup_dir(&root);
    crate::test_support::cleanup_dir(&target);
}

#[test]
fn returns_valid_themes_and_partial_failures() {
    let root = crate::test_support::unique_temp_dir("custom-theme-partial");
    write_theme(&root, "valid-one", &valid_manifest("valid-one", "obsidian"));
    write_theme(&root, "bad-one", "{not-json");

    let result = load_custom_visual_shells_from_root(&root).expect("expected scan");

    assert_eq!(result.themes.len(), 1);
    assert_eq!(result.themes[0].id, "valid-one");
    assert_eq!(result.errors.len(), 1);
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn sorts_loaded_themes_deterministically() {
    let root = crate::test_support::unique_temp_dir("custom-theme-sort");
    write_theme(&root, "z-theme", &valid_manifest("z-theme", "system"));
    write_theme(&root, "a-theme", &valid_manifest("a-theme", "pixel-pastel"));

    let result = load_custom_visual_shells_from_root(&root).expect("expected scan");
    let ids = result
        .themes
        .into_iter()
        .map(|theme| theme.id)
        .collect::<Vec<_>>();

    assert_eq!(ids, vec!["a-theme".to_string(), "z-theme".to_string()]);
    crate::test_support::cleanup_dir(&root);
}

#[test]
fn prepares_directory_without_overwriting_existing_files() {
    let root = crate::test_support::unique_temp_dir("custom-theme-prepare");
    let readme_path = root.join("README.md");
    fs::write(&readme_path, "keep me").expect("expected readme");

    let prepared_root =
        prepare_custom_visual_shells_directory_at(&root).expect("expected prepared dir");

    assert_eq!(prepared_root, root);
    assert_eq!(
        fs::read_to_string(&readme_path).expect("expected readme"),
        "keep me"
    );
    assert!(root.join("theme.example.json").exists());
    crate::test_support::cleanup_dir(&root);
}
