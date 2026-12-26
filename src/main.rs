fn main() -> std::process::ExitCode {
    // End quietly when the reader is gone, as in `whyslow doctor | head -1`, like other command-line programs.
    // SAFETY: nothing else runs yet, and the default action needs no handler.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    match whyslow::cli::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("whyslow: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
