fn main() {
    std::process::exit(orpheus_cli::run(std::env::args_os().collect()));
}
