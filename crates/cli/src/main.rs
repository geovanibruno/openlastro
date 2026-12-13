use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "openlastro-cli {} is under development",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::FAILURE
}
