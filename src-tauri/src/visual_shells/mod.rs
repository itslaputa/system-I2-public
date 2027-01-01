#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const CUSTOM_THEMES_DIR_NAME: &str = "themes";
const CUSTOM_THEME_MANIFEST_FILE_NAME: &str = "theme.json";
const CUSTOM_THEME_RUNTIME_PREFIX: &str = "custom:";
const CUSTOM_THEME_SCHEMA_VERSION: u32 = 1;
const MAX_CUSTOM_THEMES: usize = 64;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_TOKEN_ENTRIES: usize = 32;

const BUILT_IN_SHELL_IDS: &[&str] = &[
    "system",
    "obsidian",
    "media-sample",
    "pixel-pastel",
    "pixel-dark",
];

const CUSTOM_THEME_BASE_IDS: &[&str] = &["system", "obsidian", "pixel-pastel", "pixel-dark"];

const CUSTOM_THEMES_README: &str = r#"# System-I2 Custom Themes

Put each theme in its own folder under this directory:

themes/<theme-id>/theme.json

Custom themes are limited token overrides for built-in bases. They do not support CSS, selectors, JavaScript, HTML, images, SVG, fonts, URLs, animations, or layout changes.

See docs/CUSTOM_THEMES.md in the project for the complete manifest contract.
"#;

const CUSTOM_THEME_EXAMPLE_JSON: &str = r##"{
  "schemaVersion": 1,
  "id": "rose-terminal",
  "name": "Rose Terminal",
  "author": "Optional",
  "description": "Optional",
  "base": "pixel-dark",
  "tokens": {
    "text": "#F8EDF8",
    "textMuted": "#BBA9C5",
    "accent": "#F078B8",
    "accentStrong": "#65D2DF",
    "pageBackground": "#151321",
    "surface": "#211C31",
    "surfaceSoft": "#2D2640",
    "borderSoft": "#4B315F",
    "borderStrong": "#76558B",
    "radiusSm": 4,
    "radiusMd": 6,
    "shadow": {
      "x": 3,
      "y": 3,
      "blur": 0,
      "spread": 0,
      "color": "#0B0911"
    }
  }
}
"##;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomVisualShellLoadResult {
    pub themes: Vec<CustomVisualShell>,
    pub errors: Vec<CustomVisualShellValidationError>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomVisualShellValidationError {
    pub folder_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomVisualShell {
    pub id: String,
    pub runtime_id: String,
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub base: String,
    pub token_variables: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawCustomVisualShellManifest {
    schema_version: u32,
    id: String,
    name: String,
    author: Option<String>,
    description: Option<String>,
    base: String,
    tokens: RawCustomThemeTokens,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawCustomThemeTokens {
    text: Option<String>,
    text_muted: Option<String>,
    accent: Option<String>,
    accent_strong: Option<String>,
    page_background: Option<String>,
    surface: Option<String>,
    surface_soft: Option<String>,
    surface_inset: Option<String>,
    border_soft: Option<String>,
    border_strong: Option<String>,
    focus: Option<String>,
    success: Option<String>,
    warning: Option<String>,
    danger: Option<String>,
    radius_xs: Option<i32>,
    radius_sm: Option<i32>,
    radius_md: Option<i32>,
    radius_lg: Option<i32>,
    radius_nav: Option<i32>,
    shadow: Option<RawCustomThemeShadow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCustomThemeShadow {
    x: i32,
    y: i32,
    blur: i32,
    spread: i32,
    color: String,
}

pub fn load_custom_visual_shells() -> Result<CustomVisualShellLoadResult, String> {
    let root = resolve_custom_visual_shells_root()?;
    load_custom_visual_shells_from_root(&root)
}

pub fn open_custom_visual_shells_directory() -> Result<(), String> {
    let root = resolve_custom_visual_shells_root()?;
    prepare_custom_visual_shells_directory_at(&root)?;
    tauri_plugin_opener::open_path(&root, None::<&str>).map_err(|error| {
        format!(
            "failed to open custom visual shells directory at {}: {error}",
            root.display()
        )
    })
}

fn resolve_custom_visual_shells_root() -> Result<PathBuf, String> {
    Ok(crate::storage::resolve_app_config_dir()?.join(CUSTOM_THEMES_DIR_NAME))
}

pub(crate) fn load_custom_visual_shells_from_root(
    root: &Path,
) -> Result<CustomVisualShellLoadResult, String> {
    ensure_custom_visual_shells_root(root)?;

    let mut entries = fs::read_dir(root)
        .map_err(|error| {
            format!(
                "failed to read custom visual shells directory at {}: {error}",
                root.display()
            )
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            format!(
                "failed to read custom visual shells directory entry at {}: {error}",
                root.display()
            )
        })?;

    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_string());

    let mut themes = Vec::<CustomVisualShell>::new();
    let mut errors = Vec::<CustomVisualShellValidationError>::new();
    let mut seen_ids = BTreeSet::<String>::new();

    for entry in entries {
        let folder_name = match entry.file_name().into_string() {
            Ok(name) => name,
            Err(_) => {
                errors.push(CustomVisualShellValidationError {
                    folder_name: "<non-utf8>".to_string(),
                    message: "theme folder name must be valid UTF-8".to_string(),
                });
                continue;
            }
        };

        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                errors.push(CustomVisualShellValidationError {
                    folder_name,
                    message: format!("failed to read theme folder type: {error}"),
                });
                continue;
            }
        };

        if file_type.is_symlink() {
            errors.push(CustomVisualShellValidationError {
                folder_name,
                message: "theme folder must not be a symlink".to_string(),
            });
            continue;
        }

        if !file_type.is_dir() {
            continue;
        }

        if themes.len() >= MAX_CUSTOM_THEMES {
            errors.push(CustomVisualShellValidationError {
                folder_name,
                message: format!("only {MAX_CUSTOM_THEMES} custom themes can be loaded"),
            });
            continue;
        }

        match load_custom_visual_shell_from_folder(&entry.path(), &folder_name, &mut seen_ids) {
            Ok(theme) => themes.push(theme),
            Err(message) => errors.push(CustomVisualShellValidationError {
                folder_name,
                message,
            }),
        }
    }

    themes.sort_by(|left, right| left.id.cmp(&right.id));

    Ok(CustomVisualShellLoadResult { themes, errors })
}

pub(crate) fn prepare_custom_visual_shells_directory_at(root: &Path) -> Result<PathBuf, String> {
    ensure_custom_visual_shells_root(root)?;
    write_file_if_missing(&root.join("README.md"), CUSTOM_THEMES_README)?;
    write_file_if_missing(&root.join("theme.example.json"), CUSTOM_THEME_EXAMPLE_JSON)?;
    Ok(root.to_path_buf())
}

fn ensure_custom_visual_shells_root(root: &Path) -> Result<(), String> {
    match fs::symlink_metadata(root) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "custom visual shells directory must not be a symlink: {}",
            root.display()
        )),
        Ok(metadata) if !metadata.is_dir() => Err(format!(
            "custom visual shells path must be a directory: {}",
            root.display()
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::create_dir_all(root).map_err(|create_error| {
                format!(
                    "failed to create custom visual shells directory at {}: {create_error}",
                    root.display()
                )
            })
        }
        Err(error) => Err(format!(
            "failed to inspect custom visual shells directory at {}: {error}",
            root.display()
        )),
    }
}

fn write_file_if_missing(path: &Path, contents: &str) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }

    fs::write(path, contents).map_err(|error| {
        format!(
            "failed to write custom visual shells file at {}: {error}",
            path.display()
        )
    })
}

fn load_custom_visual_shell_from_folder(
    folder_path: &Path,
    folder_name: &str,
    seen_ids: &mut BTreeSet<String>,
) -> Result<CustomVisualShell, String> {
    let manifest_path = folder_path.join(CUSTOM_THEME_MANIFEST_FILE_NAME);
    let manifest_metadata = fs::symlink_metadata(&manifest_path).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            format!("missing {CUSTOM_THEME_MANIFEST_FILE_NAME}")
        } else {
            format!(
                "failed to inspect {}: {error}",
                CUSTOM_THEME_MANIFEST_FILE_NAME
            )
        }
    })?;

    if manifest_metadata.file_type().is_symlink() {
        return Err(format!(
            "{CUSTOM_THEME_MANIFEST_FILE_NAME} must not be a symlink"
        ));
    }

    if !manifest_metadata.is_file() {
        return Err(format!("{CUSTOM_THEME_MANIFEST_FILE_NAME} must be a file"));
    }

    if manifest_metadata.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "{CUSTOM_THEME_MANIFEST_FILE_NAME} must be at most {MAX_MANIFEST_BYTES} bytes"
        ));
    }

    let manifest_contents = fs::read_to_string(&manifest_path).map_err(|error| {
        format!(
            "failed to read {}: {error}",
            CUSTOM_THEME_MANIFEST_FILE_NAME
        )
    })?;

    let manifest_value = serde_json::from_str::<Value>(&manifest_contents)
        .map_err(|error| format!("invalid JSON in {CUSTOM_THEME_MANIFEST_FILE_NAME}: {error}"))?;
    let token_count = count_token_entries(&manifest_value)?;

    if token_count > MAX_TOKEN_ENTRIES {
        return Err(format!(
            "tokens must contain at most {MAX_TOKEN_ENTRIES} entries"
        ));
    }

    let manifest = serde_json::from_value::<RawCustomVisualShellManifest>(manifest_value)
        .map_err(|error| format!("invalid manifest: {error}"))?;

    validate_custom_visual_shell_manifest(manifest, folder_name, seen_ids)
}

fn count_token_entries(manifest_value: &Value) -> Result<usize, String> {
    let Some(tokens_value) = manifest_value.get("tokens") else {
        return Ok(0);
    };

    tokens_value
        .as_object()
        .map(|tokens| tokens.len())
        .ok_or_else(|| "tokens must be a JSON object".to_string())
}

fn validate_custom_visual_shell_manifest(
    manifest: RawCustomVisualShellManifest,
    folder_name: &str,
    seen_ids: &mut BTreeSet<String>,
) -> Result<CustomVisualShell, String> {
    if manifest.schema_version != CUSTOM_THEME_SCHEMA_VERSION {
        return Err(format!(
            "schemaVersion must be {CUSTOM_THEME_SCHEMA_VERSION}"
        ));
    }

    let id = manifest.id.trim();
    validate_custom_theme_id(id)?;

    if id != folder_name {
        return Err("theme folder name must match manifest id".to_string());
    }

    if BUILT_IN_SHELL_IDS.contains(&id) {
        return Err("theme id conflicts with a built-in visual shell".to_string());
    }

    if !seen_ids.insert(id.to_string()) {
        return Err("theme id conflicts with another custom theme".to_string());
    }

    let base = manifest.base.trim();
    if !CUSTOM_THEME_BASE_IDS.contains(&base) {
        return Err(format!(
            "base must be one of {}",
            CUSTOM_THEME_BASE_IDS.join(", ")
        ));
    }

    let name = validate_required_text("name", &manifest.name, 1, 80)?;
    let author = validate_optional_text("author", manifest.author, 80)?;
    let description = validate_optional_text("description", manifest.description, 300)?;
    let token_variables = map_custom_theme_tokens(&manifest.tokens)?;

    Ok(CustomVisualShell {
        id: id.to_string(),
        runtime_id: format!("{CUSTOM_THEME_RUNTIME_PREFIX}{id}"),
        name,
        author,
        description,
        base: base.to_string(),
        token_variables,
    })
}

fn validate_custom_theme_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 64 {
        return Err("id must be 1 to 64 characters".to_string());
    }

    if id.ends_with('-') {
        return Err("id must not end with '-'".to_string());
    }

    if id.contains("--") {
        return Err("id must not contain '--'".to_string());
    }

    let mut chars = id.chars();
    let Some(first_char) = chars.next() else {
        return Err("id must be 1 to 64 characters".to_string());
    };

    if !first_char.is_ascii_lowercase() && !first_char.is_ascii_digit() {
        return Err("id must start with a lowercase letter or digit".to_string());
    }

    if !id
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return Err("id may contain only lowercase letters, digits, and '-'".to_string());
    }

    Ok(())
}

fn validate_required_text(
    field_name: &str,
    value: &str,
    min_len: usize,
    max_len: usize,
) -> Result<String, String> {
    let trimmed = value.trim();
    let length = trimmed.chars().count();

    if length < min_len || length > max_len {
        return Err(format!(
            "{field_name} must be {min_len} to {max_len} characters"
        ));
    }

    Ok(trimmed.to_string())
}

fn validate_optional_text(
    field_name: &str,
    value: Option<String>,
    max_len: usize,
) -> Result<Option<String>, String> {
    let Some(value) = value else {
        return Ok(None);
    };

    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    if trimmed.chars().count() > max_len {
        return Err(format!("{field_name} must be at most {max_len} characters"));
    }

    Ok(Some(trimmed.to_string()))
}

fn map_custom_theme_tokens(
    tokens: &RawCustomThemeTokens,
) -> Result<BTreeMap<String, String>, String> {
    let mut variables = BTreeMap::<String, String>::new();

    insert_color(&mut variables, "text", "--shell-text", &tokens.text)?;
    insert_color(
        &mut variables,
        "text",
        "--shell-chart-label-strong",
        &tokens.text,
    )?;
    insert_color(
        &mut variables,
        "textMuted",
        "--shell-text-muted",
        &tokens.text_muted,
    )?;
    insert_color(
        &mut variables,
        "textMuted",
        "--shell-chart-label",
        &tokens.text_muted,
    )?;
    insert_color(&mut variables, "accent", "--shell-accent", &tokens.accent)?;
    insert_color(
        &mut variables,
        "accent",
        "--shell-chart-primary",
        &tokens.accent,
    )?;
    insert_color(
        &mut variables,
        "accent",
        "--shell-chart-primary-bar",
        &tokens.accent,
    )?;
    insert_color(
        &mut variables,
        "accent",
        "--shell-chart-current-point-border",
        &tokens.accent,
    )?;
    insert_color(
        &mut variables,
        "accentStrong",
        "--shell-accent-strong",
        &tokens.accent_strong,
    )?;
    insert_color(
        &mut variables,
        "pageBackground",
        "--shell-page-background",
        &tokens.page_background,
    )?;
    insert_color(
        &mut variables,
        "surface",
        "--shell-surface",
        &tokens.surface,
    )?;
    insert_color(
        &mut variables,
        "surface",
        "--shell-chart-current-point",
        &tokens.surface,
    )?;
    insert_color(
        &mut variables,
        "surfaceSoft",
        "--shell-surface-soft",
        &tokens.surface_soft,
    )?;
    insert_color(
        &mut variables,
        "surfaceInset",
        "--shell-surface-muted",
        &tokens.surface_inset,
    )?;
    insert_color(
        &mut variables,
        "borderSoft",
        "--shell-border-soft",
        &tokens.border_soft,
    )?;
    insert_color(
        &mut variables,
        "borderSoft",
        "--shell-chart-grid",
        &tokens.border_soft,
    )?;
    insert_color(
        &mut variables,
        "borderStrong",
        "--shell-border-strong",
        &tokens.border_strong,
    )?;
    insert_color(&mut variables, "focus", "--shell-focus", &tokens.focus)?;
    insert_color(
        &mut variables,
        "success",
        "--shell-success",
        &tokens.success,
    )?;
    insert_color(&mut variables, "warning", "--shell-warm", &tokens.warning)?;
    insert_color(&mut variables, "danger", "--shell-danger", &tokens.danger)?;
    insert_radius(
        &mut variables,
        "radiusXs",
        "--shell-radius-xs",
        tokens.radius_xs,
    )?;
    insert_radius(
        &mut variables,
        "radiusSm",
        "--shell-radius-sm",
        tokens.radius_sm,
    )?;
    insert_radius(
        &mut variables,
        "radiusMd",
        "--shell-radius-md",
        tokens.radius_md,
    )?;
    insert_radius(
        &mut variables,
        "radiusLg",
        "--shell-radius-lg",
        tokens.radius_lg,
    )?;
    insert_radius(
        &mut variables,
        "radiusNav",
        "--shell-radius-nav",
        tokens.radius_nav,
    )?;

    if let Some(shadow) = &tokens.shadow {
        let shadow_value = validate_shadow(shadow)?;
        variables.insert("--shell-shadow-soft".to_string(), shadow_value.clone());
        variables.insert("--shell-shadow-strong".to_string(), shadow_value);
    }

    Ok(variables)
}

fn insert_color(
    variables: &mut BTreeMap<String, String>,
    token_name: &str,
    variable_name: &str,
    value: &Option<String>,
) -> Result<(), String> {
    if let Some(value) = value {
        variables.insert(
            variable_name.to_string(),
            validate_strict_hex(token_name, value)?,
        );
    }

    Ok(())
}

fn insert_radius(
    variables: &mut BTreeMap<String, String>,
    token_name: &str,
    variable_name: &str,
    value: Option<i32>,
) -> Result<(), String> {
    if let Some(value) = value {
        if !(0..=32).contains(&value) {
            return Err(format!("{token_name} must be an integer from 0 to 32"));
        }

        variables.insert(variable_name.to_string(), format!("{value}px"));
    }

    Ok(())
}

fn validate_shadow(shadow: &RawCustomThemeShadow) -> Result<String, String> {
    validate_range("shadow.x", shadow.x, -8, 8)?;
    validate_range("shadow.y", shadow.y, -8, 8)?;
    validate_range("shadow.blur", shadow.blur, 0, 32)?;
    validate_range("shadow.spread", shadow.spread, -8, 8)?;
    let color = validate_strict_hex("shadow.color", &shadow.color)?;

    Ok(format!(
        "{}px {}px {}px {}px {}",
        shadow.x, shadow.y, shadow.blur, shadow.spread, color
    ))
}

fn validate_range(field_name: &str, value: i32, min: i32, max: i32) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "{field_name} must be an integer from {min} to {max}"
        ))
    }
}

fn validate_strict_hex(token_name: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    let hex_digits = trimmed.strip_prefix('#').ok_or_else(|| {
        format!("{token_name} must be a strict hex color in #RRGGBB or #RRGGBBAA format")
    })?;

    if hex_digits.len() != 6 && hex_digits.len() != 8 {
        return Err(format!(
            "{token_name} must be a strict hex color in #RRGGBB or #RRGGBBAA format"
        ));
    }

    if !hex_digits.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(format!(
            "{token_name} must be a strict hex color in #RRGGBB or #RRGGBBAA format"
        ));
    }

    Ok(trimmed.to_string())
}
