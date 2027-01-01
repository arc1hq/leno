Your items and links stay in your own state. The model keeps the view, the selection and the gesture. Apply each change and return `true`, or return `false` to refuse it.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{
    Canvas,
    canvas::{Change, End, Item, Limits, Model, Port, Side},
    theme,
};

struct Graph {
    canvas: Model,
    items: Vec<Item>,
    links: Vec<(End, End)>,
}

impl Graph {
    fn new(cx: &App) -> Self {
        Self {
            canvas: Model::fitted(cx),
            items: vec![
                Item::new("photo", "Photo", [0., 0., 160., 96.])
                    .port(Port::new("out", "image", Side::Right)),
                Item::new("blur", "Blur", [240., 40., 160., 96.])
                    .resizable(Limits { min: [120., 72.], ..Limits::default() })
                    .port(Port::new("in", "source", Side::Left)),
            ],
            links: vec![(End::new("photo", "out"), End::new("blur", "in"))],
        }
    }

    fn apply(&mut self, change: &Change) -> bool {
        match change {
            Change::Select(_) | Change::View(_) => {}
            Change::Move(moves) => {
                for (key, [x, y]) in moves {
                    for item in self.items.iter_mut().filter(|item| &item.key == key) {
                        (item.rect[0], item.rect[1]) = (*x, *y);
                    }
                }
            }
            Change::Resize(key, rect) => {
                for item in self.items.iter_mut().filter(|item| &item.key == key) {
                    item.rect = *rect;
                }
            }
            Change::Link(from, to) => self.links.push((from.clone(), to.clone())),
            Change::Delete(keys) => {
                self.items.retain(|item| !keys.contains(&item.key));
                self.links
                    .retain(|(from, to)| !keys.contains(&from.item) && !keys.contains(&to.item));
            }
        }
        true
    }
}

impl Render for Graph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let canvas = Canvas::new(theme(false), "graph", "Filters")
            .items(&self.items)
            .links(&self.links)
            .on_change(move |change, _, cx| {
                view.update(cx, |this, cx| {
                    cx.notify();
                    this.apply(change)
                })
            })
            .build(
                &self.canvas,
                |item, zoom, _, _| div().p(px(12. * zoom)).child(item.name.clone()),
                window,
                cx,
            );

        div().w(px(480.)).h(px(320.)).child(canvas)
    }
}
```

The canvas fills its parent, so give that a size. Later items are in front.

GPUI does not scale elements. Multiply the sizes in your content by the zoom it receives. Text without a size of its own follows by itself.

A link starts at the port where people begin it. To allow links only from outputs to inputs, pass a rule to `joins`. To keep a link out of a port that is taken, refuse the change. Linking two ports that are already linked is reported again, so you can unlink them.

A button inside an item keeps its press, so leave room around it where people can pick the item up. As the button takes focus, its item becomes the selected one. An element that reacts to presses without taking focus has to call `stop_propagation` on the mouse press.

Set the grid, the guides, the bounds or `read_only` with `options`. To select, zoom or read the selection from your app, use the model: `select`, `zoom` and `view().selection()`.
