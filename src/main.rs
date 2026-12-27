//! PERFOMANCE - Manajer Performa PC
//!
//! Monitoring CLI ringan + agent optimasi otomatis yang berjalan di background.
//! Dibuat dengan Rust agar hemat CPU & RAM, cocok untuk PC kantor.

mod actions;
mod agent;
mod cli;
mod config;
mod logger;
mod metrics;
mod startup;
mod util;
mod watch;
mod win;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::dispatch(&args) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ERROR: {e}");
            eprintln!("Ketik 'perfomance help' untuk bantuan.");
            std::process::ExitCode::FAILURE
        }
    }
}
