//! A demo of a surface whose items people arrange and link.
use gpui::{AnyElement, App, Context, Entity, Window, div, prelude::*, px};
use leno_gpui_ui::{
    Canvas, Editor, Input,
    canvas::{Item, Model},
    theme::{SPACE, TYPE},
    typography,
};

use super::{Gallery, moving};

pub struct Diagram {
    canvas: Model,
    pub data: moving::Diagram,
    caption: Entity<Editor>,
}

impl Diagram {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            canvas: Model::fitted(cx),
            data: moving::Diagram::default(),
            caption: cx.new(|cx| Editor::new(moving::CAPTION, window, cx)),
        }
    }
}

pub fn canvas(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let Diagram {
        canvas,
        data,
        caption,
    } = &s.diagram;
    let content = |item: &Item, zoom: f32, window: &mut Window, cx: &mut App| {
        // GPUI does not scale elements, so every size follows the zoom.
        let scaled = |mut font: leno_gpui_ui::theme::Text| {
            font.size *= zoom;
            font.line_height *= zoom;
            font
        };
        let card = div()
            .flex()
            .flex_col()
            .p(px(SPACE.group * zoom))
            .gap(px(SPACE.tight * zoom));
        if item.key == "caption" {
            let mut theme = s.theme;
            for sizes in [&mut theme.metrics.regular, &mut theme.metrics.compact] {
                sizes.control.height *= zoom;
                sizes.control.padding *= zoom;
                sizes.field = scaled(sizes.field);
            }
            theme.radii.lg *= zoom;
            theme.radii.md *= zoom;
            let label = TYPE.body_strong;
            let field = Input::new("caption-text", "Caption")
                .style_label(|el| {
                    el.text_size(px(label.size * zoom))
                        .line_height(px(label.line_height * zoom))
                })
                .disabled(s.disabled);
            return card.child(field.build(theme, caption, window, cx));
        }
        let text = caption.read(cx).text();
        let note = data.note(&item.key, text).to_owned();
        card.child(typography(div(), scaled(TYPE.body_strong)).child(item.name.clone()))
            .child(div().text_color(s.theme.muted).child(note))
    };
    let view = cx.entity();
    let canvas = Canvas::new(s.theme, "poster", "Poster")
        .options(moving::options(s.disabled))
        .items(&data.items)
        .links(&data.links)
        .joins(moving::joins)
        .on_change(move |change, _, cx| {
            view.update(cx, |s, cx| {
                s.diagram.data.apply(change);
                cx.notify();
            });
            true
        })
        .build(canvas, content, window, cx);
    let size = window.viewport_size();
    div()
        .w(size.width)
        .h(size.height)
        .child(canvas)
        .into_any_element()
}
