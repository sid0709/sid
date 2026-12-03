use std::process::ExitCode;

fn main() -> ExitCode {
    match sid_app::run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("SID: {error}");
            ExitCode::FAILURE
        }
    }
}
