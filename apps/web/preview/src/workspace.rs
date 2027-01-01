use crate::{State, samples};
use leno_rune_ui::{
    ButtonKind, Controls, Resizable, Table, Toolbar, Tree, label,
    resizable::{self, Pane},
    table::{self, Cell, Change},
    theme::{SPACE, TYPE},
    toggle,
    tree::{self, tree_from_paths},
};
use rune::{El, col, row};

#[cfg(test)]
mod tests;

pub struct Workspace {
    undone: bool,
    pub(super) panes: resizable::Model,
    pub(super) files: tree::Model,
    paths: Vec<tree::Item>,
    pub(super) invoices: table::Model,
    rows: [(&'static str, &'static str, u32); 5],
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            undone: false,
            panes: resizable::Model::default(),
            files: tree::Model::new().opened(["src"]).selected("src/main.rs"),
            paths: tree_from_paths(&samples::PATHS),
            invoices: table::Model::new(),
            rows: samples::INVOICES,
        }
    }
}

pub fn toolbar(s: &State) -> El {
    let ui = Controls::new(s.theme);
    let formats = samples::FORMATS.map(|(key, name)| {
        let pressed = s.choices.formats.is_chosen(&key.to_owned());
        ui.toggle(key, name, pressed, move |s: &mut State, _, _| {
            s.choices.formats.on(toggle::Input::Press(key.to_owned()));
        })
    });
    let travel = |key, name, enabled: bool, undone| {
        ui.disabled(!enabled)
            .button(key, name, ButtonKind::Ghost, move |s: &mut State, _| {
                s.workspace.undone = undone;
            })
    };
    let bar = Toolbar::new(s.theme, "format", "Formatting")
        .disabled(s.disabled)
        .group("Text format", formats)
        .separator()
        .button(travel("undo", "Undo", !s.workspace.undone, true))
        .button(travel("redo", "Redo", s.workspace.undone, false))
        .separator()
        .button(ui.button("share", "Share", ButtonKind::Outline, |_: &mut State, _| {}))
        .build();
    row().max_w_full().child(bar)
}

pub fn resizable(s: &State) -> El {
    let t = s.theme;
    let pane = |(title, words): (&'static str, &'static str)| {
        col()
            .padding(SPACE.group)
            .child(label(title, TYPE.body_strong, t.ink))
            .child(label(words, TYPE.body, t.muted).wrap())
    };
    let [files, preview] = samples::PANES;
    let panes = Resizable::new(t, "panes", "Project")
        .grip(true)
        .disabled(s.disabled)
        .pane(
            files.0,
            Pane::new(0.25).min(90.0).collapsible(),
            pane(files),
        )
        .pane(preview.0, Pane::new(0.75), pane(preview))
        .build(&s.workspace.panes, |s: &mut State, event, tx| {
            s.workspace.panes.on(event, tx);
        });
    col()
        .w(360.0)
        .max_w_full()
        .h(200.0)
        .radius(t.radii.lg)
        .clip_corners([t.radii.lg; 4])
        .border(t.metrics.separator, t.border)
        .fill(t.surface)
        .child(panes)
}

pub fn tree(s: &State) -> El {
    let files = Tree::new(s.theme, "files", "Files")
        .icon(&tree::files)
        .disabled(s.disabled)
        .build_reorder(
            &s.workspace.paths,
            &s.workspace.files,
            |s: &mut State, event, tx| {
                let Workspace { files, paths, .. } = &mut s.workspace;
                files.on("files", event, paths, tx);
            },
            |s: &mut State, event, tx| {
                let Workspace { files, paths, .. } = &mut s.workspace;
                if let Some(moved) = files.on_move(event, paths, tx) {
                    *paths = moved.items;
                }
            },
        );
    col().w(240.0).max_h_full().child(files)
}

pub fn table(s: &State) -> El {
    let [invoice, customer, amount] = samples::COLUMNS;
    let words = |s: &State, cell: Cell| {
        let Some((invoice, customer, amount)) = s.workspace.rows.get(cell.row) else {
            return String::new();
        };
        match cell.col {
            0 => (*invoice).into(),
            1 => (*customer).into(),
            _ => samples::amount(*amount),
        }
    };
    let invoices = Table::new(s.theme, "invoices", "Invoices")
        .column(invoice, invoice)
        .column(customer, customer)
        .column_end(amount, amount)
        .share(customer, 1.2)
        .sortable(&samples::COLUMNS)
        .selection(table::Selection::Cell)
        .disabled(s.disabled)
        .build(
            s.workspace.rows.len(),
            &s.workspace.invoices,
            words,
            |s: &mut State| &mut s.workspace.invoices,
            |s, change, _| {
                if change == Change::Sort {
                    s.workspace.sort();
                }
            },
        );
    col().w(400.0).max_w_full().max_h_full().child(invoices)
}

impl Workspace {
    fn sort(&mut self) {
        let sort = self.invoices.sort();
        self.rows = samples::INVOICES;
        if let Some(column) = sort.column() {
            self.rows.sort_by(|a, b| {
                sort.apply(match column.as_str() {
                    "Invoice" => a.0.cmp(b.0),
                    "Customer" => a.1.cmp(b.1),
                    _ => a.2.cmp(&b.2),
                })
            });
        }
    }
}
