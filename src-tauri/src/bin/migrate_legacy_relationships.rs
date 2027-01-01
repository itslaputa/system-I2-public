#[cfg(debug_assertions)]
fn main() {
    let report = match std::env::args().nth(1) {
        Some(path) => {
            system_i2_lib::relationship_migration::migrate_legacy_relationship_tasks_at_path(
                std::path::Path::new(&path),
            )
        }
        None => system_i2_lib::relationship_migration::migrate_legacy_relationship_tasks(),
    };
    match report {
        Ok(report) => println!(
            "legacy relationship migration: migrated {} task(s), created {} link(s), ensured {} people, detached {} project attachment(s) (context preserved in task notes)",
            report.migrated_tasks,
            report.links_created,
            report.people_ensured,
            report.normalized_project_attachments
        ),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(debug_assertions))]
fn main() {
    eprintln!("legacy relationship migration is available only in debug builds");
    std::process::exit(1);
}
