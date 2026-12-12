//! Write `engine/wind_samples.json`, the sample set that any engine shader can
//! be checked against.
//!
//! Run it from the project root:
//!
//! ```text
//! cargo run --release --bin wind_samples
//! ```

use std::path::PathBuf;

fn main() {
    let path = PathBuf::from("engine/wind_samples.json");
    let set = grove::wind_samples::build();
    match grove::wind_samples::save(&path, &set) {
        Ok(()) => println!("Wrote {} samples to {}", set.samples.len(), path.display()),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
