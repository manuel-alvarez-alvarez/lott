//! Write the approach `current` of the gallery. `just gallery` runs it.
//! `docs/gallery.md` tells the options.

use std::process::ExitCode;

use lott_tui::gallery::{self, Options};

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    match gallery::write(&options) {
        Ok(count) => {
            println!("Wrote {count} scene files to {}", options.out.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {}: {error}", options.out.display());
            ExitCode::FAILURE
        }
    }
}
