use system_i2_lib::import::{apply_package, preview_package};
use system_i2_lib::import::DevImportRuntime;

fn sha256_file(path: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    let mut digest = Sha256::new();
    digest.update(bytes);
    Ok(format!("{:x}", digest.finalize()))
}

fn parse_package(path: &std::path::Path) -> Result<serde_json::Value, String> {
    let raw = std::fs::read(path).map_err(|error| format!("failed to read package: {error}"))?;
    serde_json::from_slice(&raw).map_err(|error| format!("invalid package JSON: {error}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = None;
    let mut package_path = None;
    let mut source_path = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "preview" | "apply" => mode = Some(args[i].clone()),
            "--package" => {
                i += 1;
                package_path = args.get(i).cloned();
            }
            "--source" => {
                i += 1;
                source_path = args.get(i).cloned();
            }
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let Some(mode) = mode else {
        eprintln!("Usage: planning_import preview|apply --package <json> [--source <sha256>]");
        std::process::exit(2);
    };
    let Some(package_path) = package_path else {
        eprintln!("--package is required");
        std::process::exit(2);
    };
    let package = match parse_package(std::path::Path::new(&package_path)) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    if mode == "preview" {
        match preview_package(&package) {
            Ok(value) => println!("{}", serde_json::to_string_pretty(&value).unwrap()),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let runtime = match DevImportRuntime::open() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    let source_hash = match &source_path {
        Some(path) => match sha256_file(std::path::Path::new(path)) {
            Ok(hash) => hash,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        },
        None => String::new(),
    };
    match apply_package(&runtime, &package, &source_hash) {
        Ok(value) => println!("{}", serde_json::to_string_pretty(&value).unwrap()),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
