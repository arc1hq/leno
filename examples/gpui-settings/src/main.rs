use gpui::{
    App, Bounds, Context, Entity, Focusable, KeyDownEvent, Modifiers, QuitMode, Window,
    WindowAppearance, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    ButtonKind, Controls, Editor, Input, InputEvent, Panel, Popup, theme, theme::SPACE,
};

#[derive(Default)]
struct Preferences {
    name: String,
    autosave: bool,
}

struct Settings {
    name: Entity<Editor>,
    autosave: bool,
    saved: Preferences,
    discard: Popup,
    closing: bool,
}

impl Settings {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| Editor::new("", window, cx));
        name.focus_handle(cx).focus(window, cx);
        cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
            if *event == InputEvent::Submit {
                this.save(cx);
            }
            cx.notify();
        })
        .detach();
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            view.update(cx, |this, cx| this.request_close(window, cx))
                .unwrap_or(true)
        });
        Self {
            name,
            autosave: false,
            saved: Preferences::default(),
            discard: Popup::alert_dialog("discard", cx),
            closing: false,
        }
    }

    fn dirty(&self, cx: &App) -> bool {
        self.name.read(cx).text().trim() != self.saved.name || self.autosave != self.saved.autosave
    }

    fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.discard.is_open() {
            return false;
        }
        if !self.dirty(cx) {
            return true;
        }
        self.closing = true;
        self.discard.open(window, cx);
        false
    }

    fn save(&mut self, cx: &App) {
        let name = self.name.read(cx).text().trim();
        if !name.is_empty() {
            self.saved = Preferences {
                name: name.to_owned(),
                autosave: self.autosave,
            };
        }
    }

    fn confirm_discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            window.remove_window();
            return;
        }
        self.autosave = self.saved.autosave;
        self.name.update(cx, |editor, cx| {
            editor.set_text(&self.saved.name, window, cx)
        });
        self.name.focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let style = theme(dark);
        let controls = Controls::new(style);
        let dirty = self.dirty(cx);
        if !self.discard.is_open() {
            self.closing = false;
        }
        let name = Input::new("name", "Project name")
            .placeholder("Enter a project name")
            .status(if dirty { "Edited" } else { "" })
            .build(style, &self.name, window, cx);
        let autosave = controls
            .switch(
                "autosave",
                "Auto-save",
                self.autosave,
                cx.listener(|this, value: &bool, _, cx| {
                    this.autosave = *value;
                    cx.notify();
                }),
            )
            .debug_selector(|| "autosave".into());
        let save = controls
            .disabled(!dirty || self.name.read(cx).text().trim().is_empty())
            .button(
                "save",
                "Save",
                ButtonKind::Primary,
                cx.listener(|this, _, window, cx| {
                    this.save(cx);
                    this.name.focus_handle(cx).focus(window, cx);
                    cx.notify();
                }),
            )
            .debug_selector(|| "save".into());
        let discard = Panel::new(
            style,
            "Discard",
            "Discard changes?",
            if self.closing {
                "Your changes will be lost when this window closes."
            } else {
                "Your previous settings will be restored."
            },
            "Cancel",
        )
        .disabled(!dirty)
        .confirm(
            if self.closing {
                "Discard and close"
            } else {
                "Discard"
            },
            cx.listener(|this, _, window, cx| this.confirm_discard(window, cx)),
        )
        .build(&self.discard, window, cx)
        .debug_selector(|| "discard".into());
        let form = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(312.))
            .gap(px(SPACE.section))
            .child(name)
            .child(autosave)
            .child(div().flex().gap(px(SPACE.stack)).child(discard).child(save));
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(style.bg)
            .p(px(24.))
            .child(form)
            .on_key_down(|key: &KeyDownEvent, window, cx| {
                let mods = key.keystroke.modifiers;
                if key.keystroke.key == "tab" && (!mods.modified() || mods == Modifiers::shift()) {
                    if mods.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            })
    }
}

fn main() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(480.), px(340.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..WindowOptions::default()
                },
                |window, cx| {
                    window.set_window_title("Project settings");
                    cx.new(|cx| Settings::new(window, cx))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests;
