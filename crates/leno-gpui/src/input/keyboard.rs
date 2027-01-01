use super::{
    Access, Editor, clipboard,
    document::{Distance, Replacement},
    layout::Caret,
};
use gpui::{Context, KeyDownEvent, Modifiers, Window};

impl Editor {
    /// Returns whether the key submits.
    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.access == Access::Disabled || event.prefer_character_input || self.is_composing() {
            return false;
        }
        let mut submits = false;
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let mac = cx.platform_info().is_mac();
        let multiline = self.document.is_multiline();
        let command = mac && modifiers.platform;
        let edge = matches!(key, "home" | "end");
        let distance = if multiline && edge && (modifiers.control || command) {
            Distance::Document
        } else if command || edge {
            Distance::Line
        } else if (mac && modifiers.alt) || (!mac && modifiers.control) {
            // Stops between words would tell where they are in hidden text.
            if self.is_masked() {
                Distance::Line
            } else {
                Distance::Word
            }
        } else {
            Distance::Character
        };
        let editable = self.access == Access::Editable;
        let chord = modifiers.control || modifiers.alt || modifiers.platform;
        match key {
            "left" | "right" | "home" | "end" => {
                let forward = matches!(key, "right" | "end");
                let selected = self.document.selection();
                let caret = if matches!(distance, Distance::Character)
                    && !modifiers.shift
                    && !selected.is_empty()
                {
                    Caret::from(if forward {
                        selected.end
                    } else {
                        selected.start
                    })
                } else {
                    self.target(forward, distance)
                };
                self.move_to(caret, modifiers.shift, window, cx);
            }
            "up" | "down" if multiline && command => {
                let caret = self.target(key == "down", Distance::Document);
                self.move_to(caret, modifiers.shift, window, cx);
            }
            "up" | "down" | "pageup" | "pagedown" if multiline && !chord => {
                let forward = matches!(key, "down" | "pagedown");
                self.step(
                    forward,
                    key.starts_with("page"),
                    modifiers.shift,
                    window,
                    cx,
                );
            }
            "backspace" | "delete" if editable => {
                let mut range = self.document.selection();
                if range.is_empty() {
                    let forward = key == "delete";
                    let head = self.document.head();
                    let mut target = self.target(forward, distance).index;
                    if target == head {
                        target = self.target(forward, Distance::Character).index;
                    }
                    range = target.min(head)..target.max(head);
                }
                self.edit(window, cx, |doc| {
                    doc.replace(Some(range), "", Replacement::Commit);
                });
            }
            "enter" if multiline && editable && self.submits(modifiers, command) => {
                submits = !event.is_held;
            }
            "enter" if multiline && editable && !chord => {
                self.edit(window, cx, |doc| {
                    doc.replace(None, "\n", Replacement::Commit);
                });
            }
            "enter" if !multiline && !modifiers.modified() && editable => {
                submits = !event.is_held;
            }
            _ if modifiers.secondary(cx) && !modifiers.alt => {
                if !self.command(key, modifiers, window, cx) {
                    return false;
                }
            }
            _ => return false,
        }
        if submits {
            cx.emit(super::Event::Submit);
        }
        window.prevent_default();
        cx.stop_propagation();
        submits
    }

    /// Whether Enter with these modifiers submits a multiline editor.
    fn submits(&self, modifiers: Modifiers, command: bool) -> bool {
        modifiers.control
            || command
            || (self.submit == super::Submit::Return && !modifiers.modified())
    }

    fn target(&self, forward: bool, distance: Distance) -> Caret {
        match (distance, &self.layout) {
            (Distance::Line, Some(layout)) if self.document.is_multiline() => {
                layout.line_edge(&self.document, self.caret(), forward)
            }
            (
                Distance::Character | Distance::Word | Distance::Line | Distance::Document,
                Some(_) | None,
            ) => self.document.target(forward, distance).into(),
        }
    }

    fn step(
        &mut self,
        forward: bool,
        page: bool,
        extend: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(layout) = &mut self.layout else {
            return;
        };
        let selected = self.document.selection();
        let mut from = Caret {
            index: self.document.head(),
            upstream: self.upstream,
        };
        let start = if forward {
            selected.end
        } else {
            selected.start
        };
        if !extend && from.index != start {
            from = start.into();
        }
        let goal = self.goal.unwrap_or_else(|| layout.caret_x(from));
        let distance = if page {
            layout.viewport.size.height.max(layout.row_height)
        } else {
            layout.row_height
        };
        let by = if forward { distance } else { -distance };
        let caret = layout.step(&self.document, from, by, goal);
        if page {
            layout.scroll_to(layout.scroll.y + by);
        }
        self.move_to(caret, extend, window, cx);
        self.goal = Some(goal);
    }

    fn command(
        &mut self,
        key: &str,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let editable = self.access == Access::Editable;
        match key {
            "a" => self.edit(window, cx, |doc| doc.select(0..doc.text().len())),
            "c" | "x" if self.is_masked() => {}
            "c" | "x" => {
                let selected = self.document.selected();
                if !selected.is_empty() {
                    cx.write_to_clipboard(clipboard::write(&selected));
                    if key == "x" && editable {
                        self.edit(window, cx, |doc| doc.replace(None, "", Replacement::Commit));
                    }
                }
            }
            "v" if editable && !cfg!(target_family = "wasm") => {
                let item = cx.read_from_clipboard();
                if let Some(value) =
                    item.and_then(|item| clipboard::read(&item, self.display.tokens))
                {
                    self.edit(window, cx, |doc| {
                        doc.splice(None, &value, Replacement::Commit);
                    });
                }
            }
            "y" | "z" if editable => {
                self.edit(window, cx, |doc| doc.undo(key == "y" || modifiers.shift));
                self.source = super::Source::Other;
            }
            _ => return false,
        }
        true
    }
}
