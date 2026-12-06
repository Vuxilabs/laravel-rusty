use std::process::ExitCode;

fn main() -> ExitCode {
    laravel_rusty::plugins::homeworks::run(std::env::args().skip(1).collect())
}
