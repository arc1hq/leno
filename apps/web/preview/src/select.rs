use crate::{State, samples::ROLES};
use leno_rune_ui::select::{Item, Select, update};
use rune::El;

#[cfg(test)]
mod tests;

fn options(selected: &str) -> [Item<'static>; 3] {
    ROLES.map(|label| Item {
        label,
        chosen: selected == label,
        enabled: true,
    })
}

pub fn select(s: &State) -> El {
    Select::new("role", "Role").disabled(s.disabled).build(
        s.theme,
        &s.role,
        &options(s.selected),
        |s: &mut State, input, tx| {
            if let Some(at) = update(&mut s.role, "role", &options(s.selected), input, tx) {
                s.selected = ROLES[at];
            }
        },
    )
}
