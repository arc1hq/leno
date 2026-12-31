// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check<E> {
    Ok,
    Missing,
    Bad(E),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Submit,
    Blur,
    Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<E> {
    Blur,
    Edit { value: String, check: Check<E> },
    Enter,
    Submit,
    Server(Option<E>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown<'a, E> {
    Missing,
    Bad(&'a E),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict<E> {
    Valid,
    Missing,
    Bad(E),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field<E> {
    mode: Mode,
    disabled: bool,
    value: String,
    check: Check<E>,
    edited: bool,
    submitted: bool,
    verdict: Verdict<E>,
    server: Option<E>,
}

impl<E: Clone> Field<E> {
    pub fn new(initial: impl Into<String>, check: Check<E>) -> Field<E> {
        Field {
            mode: Mode::Submit,
            disabled: false,
            value: initial.into(),
            check,
            edited: false,
            submitted: false,
            verdict: Verdict::Valid,
            server: None,
        }
    }

    #[must_use]
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    pub fn disabled(&self) -> bool {
        self.disabled
    }

    fn filled(&self) -> bool {
        !self.value.is_empty()
    }

    pub fn on(&mut self, input: Input<E>) {
        if self.disabled {
            return;
        }
        match input {
            Input::Blur => {
                if self.mode == Mode::Blur {
                    self.commit();
                }
            }
            Input::Edit { value, check } => self.edit(value, check),
            Input::Enter => self.commit(),
            Input::Submit => {
                self.submitted = true;
                self.commit();
            }
            Input::Server(error) => self.server = error,
        }
    }

    fn edit(&mut self, value: String, check: Check<E>) {
        if value == self.value {
            self.check = check;
            return;
        }
        self.value = value;
        self.check = check;
        self.edited = true;
        self.server = None;
        let live = self.mode == Mode::Change || self.submitted;
        if live {
            self.commit();
            return;
        }
        let showing = matches!(self.verdict, Verdict::Missing | Verdict::Bad(_));
        if !showing {
            return;
        }
        if self.filled() {
            self.verdict = Verdict::Valid;
        } else {
            self.commit();
        }
    }

    fn commit(&mut self) {
        let loud = self.edited || self.submitted;
        self.verdict = match &self.check {
            Check::Missing if loud => Verdict::Missing,
            Check::Ok | Check::Missing => Verdict::Valid,
            Check::Bad(error) => Verdict::Bad(error.clone()),
        };
    }

    pub fn shown(&self) -> Option<Shown<'_, E>> {
        if self.disabled {
            return None;
        }
        if let Some(error) = &self.server {
            return Some(Shown::Bad(error));
        }
        match &self.verdict {
            Verdict::Valid => None,
            Verdict::Missing => Some(Shown::Missing),
            Verdict::Bad(error) => Some(Shown::Bad(error)),
        }
    }

    pub fn invalid(&self) -> bool {
        self.shown().is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submit<K> {
    pub go: bool,
    pub focus: Option<K>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form<K, E> {
    fields: Vec<(K, Field<E>)>,
}

impl<K, E> Default for Form<K, E> {
    fn default() -> Self {
        Form { fields: Vec::new() }
    }
}

impl<K: Clone + PartialEq, E: Clone> Form<K, E> {
    pub fn new() -> Form<K, E> {
        Form::default()
    }

    #[must_use]
    pub fn with(mut self, key: K, field: Field<E>) -> Self {
        self.fields.push((key, field));
        self
    }

    pub fn get(&self, key: &K) -> Option<&Field<E>> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, f)| f)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut Field<E>> {
        self.fields
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, f)| f)
    }

    pub fn on(&mut self, key: &K, input: Input<E>) {
        if let Some(field) = self.get_mut(key) {
            field.on(input);
        }
    }

    pub fn submit(&mut self) -> Submit<K> {
        for (_, field) in &mut self.fields {
            field.on(Input::Submit);
        }
        let focus = self.first_invalid();
        Submit {
            go: focus.is_none(),
            focus,
        }
    }

    pub fn server(&mut self, errors: impl IntoIterator<Item = (K, E)>) -> Option<K> {
        let mut errors: Vec<(K, E)> = errors.into_iter().collect();
        for (key, field) in &mut self.fields {
            let error = errors
                .iter()
                .position(|(k, _)| k == key)
                .map(|at| errors.swap_remove(at).1);
            field.on(Input::Server(error));
        }
        self.first_invalid()
    }

    fn first_invalid(&self) -> Option<K> {
        self.fields
            .iter()
            .find(|(_, field)| field.invalid())
            .map(|(key, _)| key.clone())
    }
}
