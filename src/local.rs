use std::process::ExitCode;

fn main() -> ExitCode {
    laravel_rust_davingm::plugins::homeworks::run(std::env::args().skip(1).collect())
}
