use std::path::Path;

#[cfg(debug_assertions)]
use std::{fs, io::ErrorKind, path::PathBuf};

pub(crate) fn ensure_dev_path_is_outside_release(path: &Path) -> Result<(), String> {
    #[cfg(debug_assertions)]
    {
        #[cfg(test)]
        if let Some(protected_root) = super::testing::load_test_protected_root() {
            return check_path(path, &[protected_root]);
        }

        let config_dir = dirs::config_dir()
            .ok_or_else(|| "failed to resolve config directory for System-I2".to_string())?;
        check_path(
            path,
            &[
                config_dir.join("System-I2"),
                config_dir.join("System-I2-Public"),
                PathBuf::from("/Applications/System-I2.app"),
                PathBuf::from("/Applications/System-I2 Public.app"),
            ],
        )
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(debug_assertions)]
fn check_path(path: &Path, protected_roots: &[PathBuf]) -> Result<(), String> {
    let rejection = || {
        format!(
            "dev System-I2 cannot access a protected release path: {}",
            path.display()
        )
    };
    if protected_roots.iter().any(|root| inside(path, root)) {
        return Err(rejection());
    }
    let resolved = resolve_path(path)?;
    for root in protected_roots {
        if inside(&resolved, &resolve_path(root)?) {
            return Err(rejection());
        }
    }
    Ok(())
}

#[cfg(debug_assertions)]
fn inside(path: &Path, root: &Path) -> bool {
    let mut components = path.components();
    root.components().all(|part| {
        components
            .next()
            .is_some_and(|candidate| candidate.as_os_str().eq_ignore_ascii_case(part.as_os_str()))
    })
}

#[cfg(debug_assertions)]
fn resolve_path(path: &Path) -> Result<PathBuf, String> {
    let absolute = std::path::absolute(path)
        .map_err(|error| format!("failed to resolve dev path {}: {error}", path.display()))?;
    resolve_existing_ancestor(&absolute)
        .map_err(|error| format!("failed to resolve dev path {}: {error}", path.display()))
}

#[cfg(debug_assertions)]
fn resolve_existing_ancestor(path: &Path) -> std::io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(_) => fs::canonicalize(path),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let (Some(parent), Some(file_name)) = (path.parent(), path.file_name()) else {
                return Err(error);
            };
            Ok(resolve_existing_ancestor(parent)?.join(file_name))
        }
        Err(error) => Err(error),
    }
}
