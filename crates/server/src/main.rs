use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "openlastro-server {} is under development",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::FAILURE
}
