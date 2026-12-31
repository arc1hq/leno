//! The command line.

use clap::builder::PossibleValuesParser;
use clap::{Args, Parser, Subcommand};

use crate::failure::plain;
use crate::source;

const AFTER: &str = "\
Exit codes:
  0  done, or nothing to do
  1  failed or refused, and nothing changed
  2  wrong command line
  3  done, but merge conflicts are left for you
  4  an answer is needed, and the error names the flag that gives it";

/// Adds Leno components to a Rust app. The files are yours to edit.
#[derive(Clone, Debug, Parser)]
#[command(name = "leno", bin_name = "leno", version, after_help = AFTER, max_term_width = 100)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
    #[command(flatten)]
    pub common: Common,
}

#[derive(Clone, Debug, Args)]
#[command(next_help_heading = "Options for every command")]
pub struct Common {
    /// The package of a workspace
    #[arg(short, long, global = true, value_name = "NAME")]
    pub package: Option<String>,
    /// Print one JSON document and ask nothing
    #[arg(long, global = true)]
    pub json: bool,
    /// Ask nothing. If an answer is needed, exit with code 4
    #[arg(long, global = true)]
    pub no_input: bool,
}

#[derive(Clone, Debug, Subcommand)]
pub enum Command {
    /// Set up Leno in this package
    Init {
        #[command(flatten)]
        setup: Setup,
        /// Print the changes and write nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Copy components into this package
    Add {
        /// Such as `button` or `select`. See them all with `leno list`
        #[arg(required = true, value_name = "COMPONENT")]
        items: Vec<String>,
        /// Replace the files of the named components, with your edits
        #[arg(long)]
        overwrite: bool,
        #[command(flatten)]
        setup: Setup,
        /// Print the changes and write nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// List the components, and which ones you have
    List,
    /// Show what you changed in the copied files
    Diff {
        /// All of them, if you name none
        #[arg(value_name = "COMPONENT")]
        items: Vec<String>,
    },
    /// Move the components to the version of this leno and keep your edits
    #[command(hide = true)]
    Update {
        /// Merge into files that Git has no copy of
        #[arg(long)]
        allow_dirty: bool,
        /// Print the changes and write nothing
        #[arg(long)]
        dry_run: bool,
    },
}

/// Needed once per package.
#[derive(Clone, Debug, Default, Args)]
pub struct Setup {
    /// What draws the app, if its dependencies do not tell
    #[arg(long, value_parser = PossibleValuesParser::new(source::renderers()))]
    pub renderer: Option<String>,
    /// The folder of the components [default: src/ui]
    #[arg(long, value_name = "FOLDER")]
    pub path: Option<String>,
}

impl Cli {
    /// The whole command, for someone to run. The patterns name every flag, so that a new one
    /// does not compile until it is here too.
    pub fn line(&self) -> String {
        let Self {
            command,
            common:
                Common {
                    package,
                    json,
                    no_input,
                },
        } = self;
        let mut line = Line(format!("leno {}", command.name()));
        match command {
            Command::Init { setup, dry_run } => {
                line.setup(setup);
                line.flag("--dry-run", *dry_run);
            }
            Command::Add {
                items,
                overwrite,
                setup,
                dry_run,
            } => {
                line.words(items);
                line.flag("--overwrite", *overwrite);
                line.setup(setup);
                line.flag("--dry-run", *dry_run);
            }
            Command::List => {}
            Command::Diff { items } => line.words(items),
            Command::Update {
                allow_dirty,
                dry_run,
            } => {
                line.flag("--allow-dirty", *allow_dirty);
                line.flag("--dry-run", *dry_run);
            }
        }
        line.value("-p", package.as_deref());
        line.flag("--json", *json);
        line.flag("--no-input", *no_input);
        line.0
    }
}

struct Line(String);

impl Line {
    fn words(&mut self, words: &[String]) {
        for word in words {
            self.0 = format!("{} {}", self.0, quoted(word));
        }
    }

    fn flag(&mut self, name: &str, given: bool) {
        if given {
            self.0 = format!("{} {name}", self.0);
        }
    }

    fn value(&mut self, name: &str, value: Option<&str>) {
        if let Some(value) = value {
            self.0 = format!("{} {name} {}", self.0, quoted(value));
        }
    }

    fn setup(&mut self, setup: &Setup) {
        let Setup { renderer, path } = setup;
        self.value("--renderer", renderer.as_deref());
        self.value("--path", path.as_deref());
    }
}

/// One word for the shell.
fn quoted(word: &str) -> String {
    let safe = |c: char| c.is_alphanumeric() || "-_./@:".contains(c);
    if !word.is_empty() && word.chars().all(safe) {
        return word.to_owned();
    }
    format!("'{}'", plain(word).replace('\'', "'\\''"))
}

impl Command {
    pub fn setup_mut(&mut self) -> Option<&mut Setup> {
        match self {
            Self::Init { setup, .. } | Self::Add { setup, .. } => Some(setup),
            Self::List | Self::Diff { .. } | Self::Update { .. } => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Init { .. } => "init",
            Self::Add { .. } => "add",
            Self::List => "list",
            Self::Diff { .. } => "diff",
            Self::Update { .. } => "update",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_back_as_the_same_command() {
        for line in [
            "leno init --renderer gpui --path src/view --dry-run -p app --json",
            "leno add button '@acme/my chart' --overwrite --path 'a b' --no-input",
            "leno update --allow-dirty --dry-run",
            "leno diff button",
            "leno list -p 'it'\\''s'",
        ] {
            let words = line
                .replace("'\\''", "\u{1}")
                .split('\'')
                .enumerate()
                .flat_map(|(index, part)| {
                    if index % 2 == 1 {
                        vec![part.replace('\u{1}', "'")]
                    } else {
                        part.split_whitespace().map(str::to_owned).collect()
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(Cli::try_parse_from(words).unwrap().line(), line);
        }
    }
}
