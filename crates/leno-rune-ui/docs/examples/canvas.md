Your items and links stay in your own state. The model keeps the view, the selection and the gesture. Pass each event to the model, then apply the changes that you accept.

```rust
use leno_rune_ui::{
    Canvas,
    canvas::{Change, End, Event, Item, Limits, Model, Port, Scene, Side},
    label, theme,
};
use rune::{Cx, El, Env, Key, Runtime, Tx, col};

struct Graph {
    canvas: Model,
    items: Vec<Item>,
    links: Vec<(End, End)>,
}

impl Graph {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        let scene = Scene {
            items: &self.items,
            joins: &|from, to| from.item != to.item,
        };
        // Drop what it returns to refuse the changes.
        let Some(asked) = self.canvas.on(event, &scene, tx) else {
            return;
        };
        for change in asked.accept(tx) {
            self.apply(change);
        }
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Select(_) | Change::View(_) => {}
            Change::Move(moves) => {
                for (key, [x, y]) in moves {
                    for item in self.items.iter_mut().filter(|item| item.key == key) {
                        (item.rect[0], item.rect[1]) = (x, y);
                    }
                }
            }
            Change::Resize(key, rect) => {
                for item in self.items.iter_mut().filter(|item| item.key == key) {
                    item.rect = rect;
                }
            }
            Change::Link(from, to) => self.links.push((from, to)),
            Change::Delete(keys) => {
                self.items.retain(|item| !keys.contains(&item.key));
                self.links
                    .retain(|(from, to)| !keys.contains(&from.item) && !keys.contains(&to.item));
            }
        }
    }
}

fn view(graph: &Graph, _: &mut Cx<Graph>) -> El {
    let style = theme(false);
    let canvas = Canvas::new(style, "graph", "Filters")
        .items(&graph.items)
        .links(&graph.links)
        .build(
            &graph.canvas,
            |item| col().padding(12.0).child(label(&*item.name, theme::TYPE.body, style.ink)),
            Graph::on,
        );
    col().size(480.0, 320.0).child(canvas)
}

let graph = Graph {
    canvas: Model::fitted(),
    items: vec![
        Item::new("photo", "Photo", [0.0, 0.0, 160.0, 96.0])
            .port(Port::new("out", "image", Side::Right)),
        Item::new("blur", "Blur", [240.0, 40.0, 160.0, 96.0])
            .resizable(Limits { min: [120.0, 72.0], ..Limits::default() })
            .port(Port::new("in", "source", Side::Left)),
    ],
    links: vec![(End::new("photo", "out"), End::new("blur", "in"))],
};
let mut app = Runtime::new(graph, view, (480.0, 320.0), Env::default());
app.frame(0.0);
app.key(Key::Tab.into());
app.key(Key::Right.into());
app.frame(0.0);
assert_eq!(app.state.canvas.view().selection(), ["blur"]);
```

The canvas fills its parent, so give that a size. Later items are in front. Draw an item at its own size, and the canvas scales it with the zoom.

A link starts at the port where people begin it. To allow links only from outputs to inputs, check both ends in `joins`. To keep a link out of a port that is taken, refuse the change. Linking two ports that are already linked is reported again, so you can unlink them.

A button inside an item keeps its press, so leave room around it where people can pick the item up.

Set the grid, the guides, the bounds or `read_only` with `options`. To select or read the selection from your app, use the model: `select` and `view().selection()`.
