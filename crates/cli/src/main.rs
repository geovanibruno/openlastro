use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [command, installation, client] = args.as_slice()
        && command == "init"
        && let Ok(url) = env::var("OL_BOOTSTRAP_URL")
    {
        match openlastro_postgres::bootstrap::initialize(&url, installation, client) {
            Ok(token) => {
                println!("{token}");
                return ExitCode::SUCCESS;
            }
            Err(reason) => eprintln!("Initialization failed ({reason:?})"),
        }
    } else {
        eprintln!("Set OL_BOOTSTRAP_URL and run openlastro-cli init INSTALLATION CLIENT");
    }
    ExitCode::FAILURE
}
