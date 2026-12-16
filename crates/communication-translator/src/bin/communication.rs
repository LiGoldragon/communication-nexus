use communication_translator::run_reference_command;

fn main() -> std::process::ExitCode {
    run_reference_command(std::env::args().skip(1))
}
