#![cfg(test)]

use super::super::bundle::create_runtime_bundle_in_folder;
use super::{RuntimeBundleFolderInput, RuntimeStatusSource};
use std::fs;

#[test]
fn rejects_runtime_bundle_creation_when_target_files_already_exist() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-existing-file");
    fs::write(bundle_dir.join("tasks.sqlite3"), "occupied").expect("expected preexisting file");

    let error = create_runtime_bundle_in_folder(RuntimeBundleFolderInput {
        bundle_dir: bundle_dir.display().to_string(),
    })
    .expect_err("expected bundle creation to reject occupied dir");

    assert!(error.contains("refusing to create runtime bundle"));
    crate::test_support::cleanup_dir(&bundle_dir);
}

#[test]
fn deserializes_none_runtime_status_source() {
    let serialized = serde_json::to_value(RuntimeStatusSource::None)
        .expect("expected runtime source to serialize");

    assert_eq!(serialized, serde_json::json!("none"));
}

#[cfg(all(unix, debug_assertions))]
#[test]
fn dev_bundle_rejects_protected_folder_and_file_links_before_opening() {
    use super::super::bundle::attach_existing_runtime_bundle;
    use super::load_runtime_status;
    use crate::storage::{with_test_protected_root, with_test_user_runtime_config_path};
    use std::os::unix::fs::symlink;

    let fixture = crate::test_support::unique_temp_dir("dev-runtime-protected-paths");
    let protected = fixture.join("installed-runtime");
    let allowed = fixture.join("dev-runtime");
    let config = fixture.join("runtime-bundle.json");
    fs::create_dir(&protected).unwrap();
    fs::create_dir(&allowed).unwrap();
    fs::write(protected.join("tasks.sqlite3"), "unchanged").unwrap();
    symlink(&protected, fixture.join("folder-alias")).unwrap();
    symlink(
        protected.join("tasks.sqlite3"),
        allowed.join("tasks.sqlite3"),
    )
    .unwrap();

    with_test_protected_root(&protected, || {
        with_test_user_runtime_config_path(&config, || {
            for path in [protected.clone(), fixture.join("folder-alias"), allowed] {
                let bundle_dir = path.display().to_string();
                fs::write(
                    &config,
                    serde_json::json!({"schemaVersion": 1, "bundleDir": bundle_dir}).to_string(),
                )
                .unwrap();
                let status = load_runtime_status();
                assert!(!status.is_ready);
                assert!(status.invalid[0].contains("protected release path"));

                let error = attach_existing_runtime_bundle(RuntimeBundleFolderInput {
                    bundle_dir: path.display().to_string(),
                })
                .unwrap_err();
                assert!(error.contains("protected release path"));
            }

            let denied = fixture.join("folder-alias").join("new");
            let error = create_runtime_bundle_in_folder(RuntimeBundleFolderInput {
                bundle_dir: denied.display().to_string(),
            })
            .unwrap_err();
            assert!(error.contains("protected release path"));
            assert!(!protected.join("new").exists());
        });
    });

    assert_eq!(
        fs::read_to_string(protected.join("tasks.sqlite3")).unwrap(),
        "unchanged"
    );
    crate::test_support::cleanup_dir(&fixture);
}

#[cfg(all(unix, debug_assertions))]
#[test]
fn dev_export_rejects_a_protected_destination_before_creating_folders() {
    use super::super::bundle::{
        create_runtime_bundle_backup_at_path, export_runtime_excel_to_path,
    };
    use super::RuntimeExportFileInput;
    use crate::storage::with_test_protected_root;
    use std::os::unix::fs::symlink;

    let fixture = crate::test_support::unique_temp_dir("dev-protected-export-path");
    let protected = fixture.join("installed-runtime");
    let alias = fixture.join("alias");
    fs::create_dir(&protected).unwrap();
    symlink(&protected, &alias).unwrap();
    let target_path = alias.join("new").join("output").display().to_string();

    with_test_protected_root(&protected, || {
        assert!(
            create_runtime_bundle_backup_at_path(RuntimeExportFileInput {
                target_path: target_path.clone(),
            })
            .unwrap_err()
            .contains("protected release path")
        );
        assert!(
            export_runtime_excel_to_path(RuntimeExportFileInput { target_path })
                .unwrap_err()
                .contains("protected release path")
        );
    });

    assert!(!protected.join("new").exists());
    crate::test_support::cleanup_dir(&fixture);
}
