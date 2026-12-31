//! The command `leno`. Each command reads the project, builds a plan, and prints or applies it.

mod apply;
mod ask;
mod cli;
mod commands;
mod failure;
mod lock;
mod manifest;
mod merge;
mod modrs;
mod output;
mod plan;
mod project;
mod registry;
mod source;
#[cfg(test)]
mod test;

use std::io::Write;
use std::process::ExitCode;

use clap::Parser;

use output::Report;

fn main() -> ExitCode {
    #[cfg(feature = "build")]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Some((first, rest)) = args.split_first()
            && first == "registry"
        {
            return match registry::build::run(rest) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            };
        }
    }
    let cli = cli::Cli::parse();
    let (name, json) = (cli.command.name(), cli.common.json);
    let report = match commands::run(cli) {
        Ok(report) => report,
        Err(failure) => {
            if !json {
                print(&mut std::io::stderr(), &output::failure(&failure));
            }
            Report::failed(name, &failure)
        }
    };
    if json {
        print(&mut std::io::stdout(), &report.json());
    } else if report.exit_code == 0 || report.exit_code == 3 {
        print(&mut std::io::stdout(), &report.text());
    }
    ExitCode::from(report.exit_code)
}

/// A closed pipe, as in `leno list | head`, is not an error.
fn print(to: &mut impl Write, text: &str) {
    let _ = to.write_all(text.as_bytes()).and_then(|()| to.flush());
}
