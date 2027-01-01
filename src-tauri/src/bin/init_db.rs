fn main() {
    let mut paths = std::env::args_os().skip(1);
    let first = paths.next();
    if paths.next().is_some() {
        eprintln!("Usage: init_db [database_path]");
        std::process::exit(2);
    }
    let result = match first {
        Some(path) => system_i2_lib::storage::init_database_at_path(std::path::Path::new(&path)),
        None => system_i2_lib::storage::init_database(),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
