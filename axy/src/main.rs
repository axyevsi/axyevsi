//! axy — the package manager for axyevsi Linux.

use axy::cli;
use clap::Parser;

fn main() {
    let cli = cli::Cli::parse();
    if let Err(e) = cli::run(cli) {
        eprintln!("axy: error: {e:#}");
        std::process::exit(1);
    }
}
