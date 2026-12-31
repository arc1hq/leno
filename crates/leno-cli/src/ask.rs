//! Questions in a terminal: a numbered list, and stopping is always the default.

use std::io::{self, BufRead, IsTerminal, Write};

use crate::failure::{Failure, Question, Result};

#[derive(Clone, Copy)]
pub struct Asker {
    terminal: bool,
}

impl Asker {
    /// `allowed` is false with `--no-input` or `--json`.
    pub fn new(allowed: bool) -> Self {
        let ci = std::env::var_os("CI").is_some_and(|value| !value.is_empty() && value != "false");
        Self {
            terminal: allowed && !ci && io::stdin().is_terminal() && io::stderr().is_terminal(),
        }
    }

    /// The index of the answer for each question, or an error that lists the flags.
    pub fn ask(self, questions: Vec<Question>) -> Result<Vec<usize>> {
        if questions.is_empty() {
            return Ok(Vec::new());
        }
        if !self.terminal {
            return Err(Failure::unanswered(questions));
        }
        let mut answers = Vec::new();
        for question in &questions {
            answers.push(one(question, &mut io::stdin().lock(), &mut io::stderr())?);
        }
        Ok(answers)
    }
}

fn one(question: &Question, input: &mut impl BufRead, output: &mut impl Write) -> Result<usize> {
    let stopped = || Failure::new("stopped", "stopped. Nothing changed");
    let mut show = || {
        writeln!(output, "{}.", question.text)?;
        for (index, answer) in question.answers.iter().enumerate() {
            writeln!(output, "  {}  {}", index + 1, answer.effect)?;
        }
        write!(output, "Number, or Enter to stop: ")?;
        output.flush()
    };
    loop {
        show().map_err(|_| stopped())?;
        let mut line = String::new();
        if input.read_line(&mut line).map_err(|_| stopped())? == 0 || line.trim().is_empty() {
            return Err(stopped());
        }
        if let Ok(number @ 1..) = line.trim().parse::<usize>()
            && number <= question.answers.len()
        {
            return Ok(number - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::Answer;

    #[test]
    fn a_number_answers_and_everything_else_stops_or_repeats() {
        let answer = |effect: &str| Answer {
            flag: String::new(),
            effect: effect.to_owned(),
            run: String::new(),
        };
        let question = Question {
            code: "x",
            text: "Which".to_owned(),
            path: None,
            answers: vec![answer("a"), answer("b")],
        };
        let ask = |input: &str| {
            one(&question, &mut input.as_bytes(), &mut Vec::new()).map_err(|error| error.code)
        };
        assert_eq!(ask("2\n"), Ok(1));
        assert_eq!(ask("7\nx\n1\n"), Ok(0));
        assert_eq!(ask("\n"), Err("stopped"));
        assert_eq!(ask(""), Err("stopped"));
    }
}
