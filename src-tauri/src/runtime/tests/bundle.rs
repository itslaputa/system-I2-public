#![cfg(test)]

use super::super::bundle::{create_runtime_bundle_backup_to_dir, export_runtime_excel_to_dir};
use super::{
    attach_existing_runtime_bundle, create_runtime_bundle_backup_at_path,
    create_runtime_bundle_in_app_data_dir, create_runtime_bundle_in_folder,
    export_runtime_excel_to_path, RuntimeBundleFolderInput, RuntimeExportFileInput, RuntimeStatus,
    RuntimeStatusSource,
};
use rusqlite::params;
use serde_json::json;
use std::fs;
use std::path::Path;

#[test]
fn deserializes_runtime_bundle_folder_input_from_camel_case_json() {
    let input = serde_json::from_value::<RuntimeBundleFolderInput>(json!({
        "bundleDir": "/tmp/system-i2-bundle"
    }))
    .expect("expected runtime bundle folder input");

    assert_eq!(input.bundle_dir, "/tmp/system-i2-bundle");
}

#[test]
fn deserializes_runtime_export_file_input_from_camel_case_json() {
    let input = serde_json::from_value::<RuntimeExportFileInput>(json!({
        "targetPath": "/tmp/system-i2-export"
    }))
    .expect("expected runtime export file input");

    assert_eq!(input.target_path, "/tmp/system-i2-export");
}

#[test]
fn serializes_runtime_status_using_camel_case_and_kebab_case_source() {
    let serialized = serde_json::to_value(RuntimeStatus {
        is_ready: true,
        bundle_dir: Some("/tmp/system-i2-bundle".to_string()),
        source: RuntimeStatusSource::UserConfig,
        missing: vec![],
        invalid: vec![],
        details: vec!["bundle is ready".to_string()],
    })
    .expect("expected runtime status to serialize");

    assert_eq!(
        serialized,
        json!({
            "isReady": true,
            "bundleDir": "/tmp/system-i2-bundle",
            "source": "user-config",
            "missing": [],
            "invalid": [],
            "details": ["bundle is ready"]
        })
    );
}

#[test]
fn creates_runtime_bundle_in_explicit_folder_and_persists_user_config() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-create-folder");
    let user_runtime_config_path =
        crate::test_support::unique_temp_json_path("runtime-create-folder-config");

    let status =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            create_runtime_bundle_in_folder(RuntimeBundleFolderInput {
                bundle_dir: bundle_dir.display().to_string(),
            })
            .expect("expected runtime bundle creation")
        });

    assert!(status.is_ready);
    assert_eq!(status.source, RuntimeStatusSource::UserConfig);
    assert!(bundle_dir.join("tasks.sqlite3").exists());
    assert!(bundle_dir.join("task_categories.json").exists());
    assert!(bundle_dir.join("task_category_change_log.log").exists());
    assert!(bundle_dir.join("project_categories.json").exists());

    let user_config_contents =
        fs::read_to_string(&user_runtime_config_path).expect("expected user runtime config file");
    assert!(user_config_contents.contains(&bundle_dir.display().to_string()));

    cleanup_runtime_bundle_fixture(&bundle_dir, &user_runtime_config_path);
}

#[test]
fn attaches_existing_runtime_bundle_and_persists_user_config() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-attach-existing");
    let user_runtime_config_path =
        crate::test_support::unique_temp_json_path("runtime-attach-existing-config");
    crate::storage::init_database_at_path(&bundle_dir.join("tasks.sqlite3"))
        .expect("expected temp sqlite init");
    crate::test_support::seed_minimal_category_file(&bundle_dir.join("task_categories.json"));
    crate::test_support::seed_minimal_project_category_file(
        &bundle_dir.join("project_categories.json"),
    );
    fs::write(bundle_dir.join("task_category_change_log.log"), "")
        .expect("expected change log file");

    let status =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            attach_existing_runtime_bundle(RuntimeBundleFolderInput {
                bundle_dir: bundle_dir.display().to_string(),
            })
            .expect("expected existing runtime bundle attach")
        });

    assert!(status.is_ready);
    assert_eq!(status.source, RuntimeStatusSource::UserConfig);

    let user_config_contents =
        fs::read_to_string(&user_runtime_config_path).expect("expected user runtime config file");
    assert!(user_config_contents.contains(&bundle_dir.display().to_string()));

    cleanup_runtime_bundle_fixture(&bundle_dir, &user_runtime_config_path);
}

#[test]
fn creates_runtime_bundle_in_default_app_data_dir_under_overridden_config_parent() {
    let config_dir = crate::test_support::unique_temp_dir("runtime-app-data");
    let user_runtime_config_path = config_dir.join("runtime-bundle.json");
    let app_data_dir = config_dir.join("Data");

    let status =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            create_runtime_bundle_in_app_data_dir()
                .expect("expected app data runtime bundle creation")
        });

    assert!(status.is_ready);
    assert_eq!(status.source, RuntimeStatusSource::UserConfig);
    assert_eq!(
        status.bundle_dir.as_deref(),
        Some(app_data_dir.to_str().unwrap())
    );
    let db = rusqlite::Connection::open_with_flags(
        app_data_dir.join("tasks.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .expect("expected a new journal database");
    for table in [
        "relationship_people",
        "tasks",
        "projects",
        "goals",
        "planning_periods",
    ] {
        let count: i64 = db
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .expect("expected journal table");
        assert_eq!(count, 0, "fresh journal should have no rows in {table}");
    }
    drop(db);
    assert!(app_data_dir.join("task_categories.json").exists());
    assert!(app_data_dir.join("task_category_change_log.log").exists());
    assert!(app_data_dir.join("project_categories.json").exists());
    assert!(user_runtime_config_path.exists());

    cleanup_runtime_bundle_fixture(&app_data_dir, &user_runtime_config_path);
    crate::test_support::cleanup_dir(&config_dir);
}

#[test]
fn creates_restorable_zip_with_tasks_still_in_the_wal() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-backup-bundle");
    let backup_dir = crate::test_support::unique_temp_dir("runtime-backup-target");
    let user_runtime_config_path =
        crate::test_support::unique_temp_json_path("runtime-backup-config");

    crate::storage::init_database_at_path(&bundle_dir.join("tasks.sqlite3"))
        .expect("expected temp sqlite init");
    crate::test_support::seed_minimal_category_file(&bundle_dir.join("task_categories.json"));
    crate::test_support::seed_minimal_project_category_file(
        &bundle_dir.join("project_categories.json"),
    );
    fs::write(bundle_dir.join("task_category_change_log.log"), "")
        .expect("expected change log file");
    let writer = rusqlite::Connection::open(bundle_dir.join("tasks.sqlite3")).unwrap();
    writer
        .execute_batch(
            "
        PRAGMA journal_mode=WAL;
        PRAGMA wal_autocheckpoint=0;
        INSERT INTO tasks (category_id, date, time_length) VALUES ('logic', '2026-04-01', 47);
    ",
        )
        .unwrap();
    assert!(
        fs::metadata(bundle_dir.join("tasks.sqlite3-wal"))
            .unwrap()
            .len()
            > 32
    );
    fs::write(
        &user_runtime_config_path,
        format!(
            "{{\"schemaVersion\":1,\"bundleDir\":\"{}\"}}",
            bundle_dir.display()
        ),
    )
    .expect("expected user runtime config");

    let result =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            create_runtime_bundle_backup_to_dir(&backup_dir)
        })
        .expect("expected runtime backup");

    let backup_path = Path::new(&result.backup_path);
    assert!(backup_path.exists());
    assert_eq!(backup_path.parent(), Some(backup_dir.as_path()));

    let backup_bytes = fs::read(backup_path).expect("expected backup zip to read");
    assert!(backup_bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]));
    assert!(contains_bytes(&backup_bytes, b"/tasks.sqlite3"));
    assert!(contains_bytes(&backup_bytes, b"/task_categories.json"));
    assert!(contains_bytes(
        &backup_bytes,
        b"/task_category_change_log.log",
    ));
    assert!(contains_bytes(&backup_bytes, b"/project_categories.json"));
    assert!(!contains_bytes(&backup_bytes, b"/tasks.sqlite3-wal"));
    assert!(!contains_bytes(&backup_bytes, b"/tasks.sqlite3-shm"));

    // A stored ZIP local header precedes the database bytes in the first entry.
    let size = u32::from_le_bytes(backup_bytes[18..22].try_into().unwrap()) as usize;
    let name_len = u16::from_le_bytes(backup_bytes[26..28].try_into().unwrap()) as usize;
    let extra_len = u16::from_le_bytes(backup_bytes[28..30].try_into().unwrap()) as usize;
    assert!(backup_bytes[30..30 + name_len].ends_with(b"/tasks.sqlite3"));
    let data_start = 30 + name_len + extra_len;
    let restored_path = backup_dir.join("restored.sqlite3");
    fs::write(&restored_path, &backup_bytes[data_start..data_start + size]).unwrap();
    let restored = rusqlite::Connection::open(&restored_path).unwrap();
    let integrity: String = restored
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    let bad_foreign_keys: i64 = restored
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    let minutes: i64 = restored
        .query_row("SELECT time_length FROM tasks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    assert_eq!(bad_foreign_keys, 0);
    assert_eq!(minutes, 47);

    drop(restored);
    drop(writer);

    cleanup_runtime_bundle_fixture(&bundle_dir, &user_runtime_config_path);
    crate::test_support::cleanup_dir(&backup_dir);
}

#[test]
fn creates_zip_backup_at_selected_path_and_adds_extension() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-backup-selected-bundle");
    let backup_dir = crate::test_support::unique_temp_dir("runtime-backup-selected-target");
    let user_runtime_config_path =
        crate::test_support::unique_temp_json_path("runtime-backup-selected-config");

    crate::storage::init_database_at_path(&bundle_dir.join("tasks.sqlite3"))
        .expect("expected temp sqlite init");
    crate::test_support::seed_minimal_category_file(&bundle_dir.join("task_categories.json"));
    crate::test_support::seed_minimal_project_category_file(
        &bundle_dir.join("project_categories.json"),
    );
    fs::write(bundle_dir.join("task_category_change_log.log"), "")
        .expect("expected change log file");
    fs::write(
        &user_runtime_config_path,
        format!(
            "{{\"schemaVersion\":1,\"bundleDir\":\"{}\"}}",
            bundle_dir.display()
        ),
    )
    .expect("expected user runtime config");

    let requested_path = backup_dir.join("picked-runtime-backup");
    let result =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            create_runtime_bundle_backup_at_path(RuntimeExportFileInput {
                target_path: requested_path.display().to_string(),
            })
        })
        .expect("expected selected runtime backup");

    let backup_path = Path::new(&result.backup_path);
    assert_eq!(backup_path, backup_dir.join("picked-runtime-backup.zip"));
    assert!(backup_path.exists());

    cleanup_runtime_bundle_fixture(&bundle_dir, &user_runtime_config_path);
    crate::test_support::cleanup_dir(&backup_dir);
}

#[test]
fn exports_runtime_database_to_excel_with_full_category_paths() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-excel-bundle");
    let export_dir = crate::test_support::unique_temp_dir("runtime-excel-target");
    let user_runtime_config_path =
        crate::test_support::unique_temp_json_path("runtime-excel-config");
    let sqlite_path = bundle_dir.join("tasks.sqlite3");

    crate::storage::init_database_at_path(&sqlite_path).expect("expected temp sqlite init");
    fs::write(
        bundle_dir.join("task_categories.json"),
        r#"[
  {
    "id": "money",
    "label": "Деньги",
    "children": [
      {
        "id": "money-repeat",
        "label": "Повтор"
      }
    ]
  },
  {
    "id": "logic",
    "label": "Логика",
    "children": [
      {
        "id": "logic-repeat",
        "label": "Повтор"
      }
    ]
  }
]
"#,
    )
    .expect("expected category file");
    fs::write(
        bundle_dir.join("project_categories.json"),
        r#"[
            {"id":"book","label":"Книга","order":0},
            {"id":"video","label":"Видео","order":1,"isArchived":true,
             "actions":[{"id":"voice","label":"Озвучка","isArchived":true}]}
        ]"#,
    )
    .expect("expected project type file");
    fs::write(bundle_dir.join("task_category_change_log.log"), "")
        .expect("expected change log file");
    fs::write(
        &user_runtime_config_path,
        format!(
            "{{\"schemaVersion\":1,\"bundleDir\":\"{}\"}}",
            bundle_dir.display()
        ),
    )
    .expect("expected user runtime config");

    {
        let connection = rusqlite::Connection::open(&sqlite_path).expect("expected connection");
        connection
            .execute(
                "INSERT INTO projects (name, project_category_id, note) VALUES (?1, ?2, ?3)",
                params!["Проект экспорт", "book", "Заметка проекта"],
            )
            .expect("expected project insert");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    "money-repeat",
                    45_i64,
                    "2026-06-26",
                    1_i64,
                    0_i64,
                    "Комментарий & текст"
                ],
            )
            .expect("expected first task insert");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, project_id, is_project_closing_task, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    "logic-repeat",
                    30_i64,
                    "2026-06-27",
                    rusqlite::types::Null,
                    0_i64,
                    "Другой комментарий"
                ],
            )
            .expect("expected second task insert");
        connection
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id) VALUES ('Тест А', 'friend')",
                [],
            )
            .expect("expected first same-name person insert");
        connection
            .execute(
                "INSERT INTO relationship_people (name, relationship_type_id) VALUES ('Тест А', 'family')",
                [],
            )
            .expect("expected second same-name person insert");
        connection
            .execute(
                "INSERT INTO tasks (category_id, time_length, date, interaction_type_id)
                 VALUES ('10036', 120, '2026-06-28', 'walk')",
                [],
            )
            .expect("expected relationship task insert");
        connection
            .execute(
                "INSERT INTO task_relationship_participants (task_id, person_id) VALUES (3, 1), (3, 2)",
                [],
            )
            .expect("expected relationship participant inserts");
        connection
            .execute_batch(
                "
            INSERT INTO tasks (category_id, time_length, date, project_id)
                VALUES ('logic-repeat', 15, '2026-06-29', 1);
            INSERT INTO task_project_context VALUES
                (1, 'video', 'voice', 1), (4, 'video', NULL, 0);
        ",
            )
            .expect("expected persisted project contexts");
    }

    let result =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            export_runtime_excel_to_dir(&export_dir)
        })
        .expect("expected Excel export");

    let export_path = Path::new(&result.export_path);
    assert!(export_path.exists());
    assert_eq!(
        export_path.extension().and_then(|value| value.to_str()),
        Some("xlsx")
    );

    let export_bytes = fs::read(export_path).expect("expected Excel export to read");
    assert!(export_bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]));
    assert!(contains_bytes(&export_bytes, b"xl/worksheets/sheet1.xml"));
    assert!(contains_bytes(&export_bytes, "Деньги / Повтор".as_bytes()));
    assert!(contains_bytes(&export_bytes, "Логика / Повтор".as_bytes()));
    assert!(contains_bytes(
        &export_bytes,
        "Комментарий &amp; текст".as_bytes()
    ));
    assert!(contains_bytes(&export_bytes, "Проект экспорт".as_bytes()));
    assert!(contains_bytes(&export_bytes, "Книга".as_bytes()));
    assert!(contains_bytes(&export_bytes, b"interaction_type_id"));
    assert!(contains_bytes(&export_bytes, b"participant_ids"));
    assert!(contains_bytes(&export_bytes, b"Record Participants"));
    assert!(contains_bytes(&export_bytes, b"Relationship People"));
    assert!(contains_bytes(&export_bytes, b"1, 2"));
    assert!(contains_bytes(&export_bytes, "Тест А, Тест А".as_bytes()));
    assert_eq!(count_bytes(&export_bytes, b"<v>120</v>"), 1);
    let xml = String::from_utf8_lossy(&export_bytes);
    let captured_row = xml
        .split("<row r=\"2\">")
        .nth(1)
        .unwrap()
        .split("</row>")
        .next()
        .unwrap();
    assert!(captured_row.contains(r#"<c r="C2"><v>45</v></c>"#));
    assert!(captured_row.contains(r#"<c r="M2" t="inlineStr"><is><t>book</t></is></c>"#));
    assert!(captured_row.contains(r#"<c r="R2" t="inlineStr"><is><t>video</t></is></c>"#));
    assert!(captured_row.contains(r#"<c r="S2" t="inlineStr"><is><t>Видео</t></is></c>"#));
    assert!(captured_row.contains(r#"<c r="T2" t="inlineStr"><is><t>voice</t></is></c>"#));
    assert!(captured_row.contains(r#"<c r="U2" t="inlineStr"><is><t>Озвучка</t></is></c>"#));
    assert!(captured_row.contains(r#"<c r="V2" t="inlineStr"><is><t>capture</t></is></c>"#));
    assert!(xml.contains(r#"<c r="V5" t="inlineStr"><is><t>migration</t></is></c>"#));

    cleanup_runtime_bundle_fixture(&bundle_dir, &user_runtime_config_path);
    crate::test_support::cleanup_dir(&export_dir);
}

#[test]
fn exports_runtime_database_to_selected_excel_path_and_adds_extension() {
    let bundle_dir = crate::test_support::unique_temp_dir("runtime-excel-selected-bundle");
    let export_dir = crate::test_support::unique_temp_dir("runtime-excel-selected-target");
    let user_runtime_config_path =
        crate::test_support::unique_temp_json_path("runtime-excel-selected-config");

    crate::storage::init_database_at_path(&bundle_dir.join("tasks.sqlite3"))
        .expect("expected temp sqlite init");
    crate::test_support::seed_minimal_category_file(&bundle_dir.join("task_categories.json"));
    crate::test_support::seed_minimal_project_category_file(
        &bundle_dir.join("project_categories.json"),
    );
    fs::write(bundle_dir.join("task_category_change_log.log"), "")
        .expect("expected change log file");
    fs::write(
        &user_runtime_config_path,
        format!(
            "{{\"schemaVersion\":1,\"bundleDir\":\"{}\"}}",
            bundle_dir.display()
        ),
    )
    .expect("expected user runtime config");

    let requested_path = export_dir.join("picked-runtime-export");
    let result =
        crate::storage::with_test_user_runtime_config_path(&user_runtime_config_path, || {
            export_runtime_excel_to_path(RuntimeExportFileInput {
                target_path: requested_path.display().to_string(),
            })
        })
        .expect("expected selected Excel export");

    let export_path = Path::new(&result.export_path);
    assert_eq!(export_path, export_dir.join("picked-runtime-export.xlsx"));
    assert!(export_path.exists());

    cleanup_runtime_bundle_fixture(&bundle_dir, &user_runtime_config_path);
    crate::test_support::cleanup_dir(&export_dir);
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn count_bytes(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

fn cleanup_runtime_bundle_fixture(bundle_dir: &Path, user_runtime_config_path: &Path) {
    crate::test_support::cleanup_dir(bundle_dir);
    crate::test_support::cleanup_file(user_runtime_config_path);
}
