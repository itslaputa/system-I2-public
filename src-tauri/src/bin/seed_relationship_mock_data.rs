#[cfg(debug_assertions)]
fn main() {
    match system_i2_lib::relationship_mock::seed_dev_relationship_mock_data() {
        Ok(count) => {
            println!("seeded {count} mock relationship tasks into the selected dev runtime")
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(debug_assertions))]
fn main() {
    eprintln!("relationship mock data is available only in debug builds");
    std::process::exit(1);
}
