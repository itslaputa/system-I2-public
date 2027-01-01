#[cfg(debug_assertions)]
fn main() {
    if let Err(error) = system_i2_lib::relationships::seed_dev_relationship_people() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(not(debug_assertions))]
fn main() {
    eprintln!("relationship fixtures are available only in debug builds");
    std::process::exit(1);
}
