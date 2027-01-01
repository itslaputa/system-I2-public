// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use system_i2_lib::mcp::{self, Access};

fn main() {
    // A stdio client owns stdout. Never start the WebView or run startup migrations here.
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--mcp")) {
        let access = match args.next() {
            None => Access::ReadOnly,
            Some(flag) if flag == "--allow-write" && args.next().is_none() => Access::ReadWrite,
            _ => {
                eprintln!("Usage: system-i2 --mcp [--allow-write]");
                std::process::exit(2);
            }
        };
        if let Err(error) = mcp::serve(access) {
            eprintln!("System-I2 MCP: {error}");
            std::process::exit(1);
        }
        return;
    }
    system_i2_lib::run()
}
