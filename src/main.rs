mod engine;
mod errors;
mod io;
mod model;

use clap::Parser;

use crate::engine::Engine;
use crate::errors::EngineError;

#[derive(Parser, Debug)]
#[command(version, about = "CLI payments engine")]
struct Args {
    /// Input CSV path
    input: String,

    /// Strict mode: treat malformed rows as fatal errors
    #[arg(long)]
    strict: bool,
}

fn main() {
    let args = Args::parse();

    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(args: &Args) -> Result<(), EngineError> {
    let mut engine = Engine::new(1024, 1024);
    io::process_csv(&args.input, &mut engine, args.strict)?;
    io::write_accounts_to_stdout(&engine)?;
    Ok(())
}
