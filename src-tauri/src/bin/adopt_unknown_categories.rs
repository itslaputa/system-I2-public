#[cfg(debug_assertions)]
fn main() {
    match system_i2_lib::categories::adopt_unknown_categories() {
        Ok(0) => println!("no unknown task category ids to adopt"),
        Ok(count) => {
            println!("adopted {count} unknown task category ids as transparent root nodes")
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(debug_assertions))]
fn main() {
    eprintln!("category adoption is available only in debug builds");
    std::process::exit(1);
}
