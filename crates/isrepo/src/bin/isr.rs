use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(isrepo::run(std::env::args_os()))
}
