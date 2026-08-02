//! Standalone compatibility matrix generator.
//!
//! Prints the declared compatibility matrix as JSON without executing the
//! certification suite. Used by `scripts/generate-compatibility-matrix.sh`.
//!
//! Run: `cargo run -q -p musterbox-certification --example compatibility_matrix`

fn main() {
    let sdk_version =
        musterbox_certification::matrix::generate_declared_matrix(musterbox_sdk::SDK_VERSION);
    match serde_json::to_string_pretty(&sdk_version) {
        Ok(json) => println!("{json}"),
        Err(e) => {
            eprintln!("error serializing compatibility matrix: {e}");
            std::process::exit(1);
        }
    }
}
