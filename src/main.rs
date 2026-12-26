fn main() -> std::process::ExitCode {
    match whyslow::cli::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("whyslow: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
