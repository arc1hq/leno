use crate::{State, moving};
use leno_rune_ui::{
    Canvas, Input,
    canvas::{Event, Item, Model, Scene},
    label,
    theme::{SPACE, TYPE},
};
use rune::{El, TextEdit, Tx, col};

#[cfg(test)]
mod tests;

pub struct Diagram {
    pub(super) canvas: Model,
    pub(super) data: moving::Diagram,
    pub(super) caption: TextEdit,
}

impl Default for Diagram {
    fn default() -> Self {
        Self {
            canvas: Model::fitted(),
            data: moving::Diagram::default(),
            caption: TextEdit::new(moving::CAPTION),
        }
    }
}

pub fn canvas(s: &State) -> El {
    let Diagram {
        canvas,
        data,
        caption,
    } = &s.diagram;
    let content = |item: &Item| {
        let card = col().w_full().padding(SPACE.group).gap(SPACE.tight);
        if item.key == "caption" {
            let field = Input::new("caption-text", "Caption").disabled(s.disabled);
            return card.child(field.build(
                s.theme,
                caption,
                |s: &mut State| &mut s.diagram.caption,
                |_, _, _| {},
            ));
        }
        let note = data.note(&item.key, &caption.text);
        card.child(label(item.name.as_str(), TYPE.body_strong, s.theme.ink))
            .child(label(note, TYPE.body, s.theme.muted).wrap())
    };
    let canvas = Canvas::new(s.theme, "poster", "Poster")
        .options(moving::options(s.disabled))
        .items(&data.items)
        .links(&data.links)
        .build(canvas, content, |s: &mut State, event, tx| {
            s.diagram.on(event, tx);
        });
    col().w_full().h_full().child(canvas)
}

impl Diagram {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let scene = Scene {
            items: &self.data.items,
            joins: &moving::joins,
        };
        if let Some(asked) = self.canvas.on(event, &scene, tx) {
            for change in asked.accept(tx) {
                self.data.apply(&change);
            }
        }
    }
}
