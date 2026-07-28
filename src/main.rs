use clap::Parser;

#[derive(Parser)]
#[command(about = "A focused Forgejo pull request CLI")]
struct Cli {}

fn main() {
    Cli::parse();
}
