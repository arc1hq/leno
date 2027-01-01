mod canvas;
mod dates;
mod lists;
mod patterns;
mod pointer;
mod text;
mod timing;

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Exercise {
    hint: &'static str,
    actions: &'static [&'static str],
    apply: Box<dyn FnMut(usize) -> String>,
}

fn demo(
    hint: &'static str,
    actions: &'static [&'static str],
    apply: impl FnMut(usize) -> String + 'static,
) -> Exercise {
    Exercise {
        hint,
        actions,
        apply: Box::new(apply),
    }
}

#[wasm_bindgen]
impl Exercise {
    pub fn start(module: &str) -> Option<Self> {
        lists::example(module)
            .or_else(|| canvas::example(module))
            .or_else(|| timing::example(module))
            .or_else(|| pointer::example(module))
            .or_else(|| text::example(module))
            .or_else(|| dates::example(module))
            .or_else(|| patterns::example(module))
    }

    pub fn hint(&self) -> String {
        self.hint.into()
    }

    pub fn actions(&self) -> Vec<String> {
        self.actions.iter().map(ToString::to_string).collect()
    }

    pub fn send(&mut self, index: usize) -> Option<String> {
        (index < self.actions.len()).then(|| (self.apply)(index))
    }
}
