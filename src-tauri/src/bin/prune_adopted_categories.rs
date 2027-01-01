#[cfg(debug_assertions)]
fn main() {
    match system_i2_lib::categories::prune_adopted_categories() {
        Ok(0) => println!("no adopted id-labeled category nodes to prune"),
        Ok(count) => println!(
            "pruned {count} adopted id-labeled category node(s); their task rows stay legacy \
             and must be re-adopted before their history can appear in Analytics"
        ),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(debug_assertions))]
fn main() {
    eprintln!("category pruning is available only in debug builds");
    std::process::exit(1);
}
