use super::{Gallery, Settings, chats, media, samples};
use gpui::{
    App, Application, AsyncApp, Context, Div, KeyUpEvent, MouseButton, MouseUpEvent, Pixels, Point,
    Window, WindowHandle, WindowOptions, prelude::*,
};
use gpui_platform_web::WebPlatform;
use leno_gpui_ui::{
    file_input::{Chosen, Picked, Refused, Source},
    primitives::file_input::File,
};
use std::{
    borrow::Cow,
    cell::{Cell, OnceCell},
    rc::Rc,
};
use wasm_bindgen::prelude::*;

thread_local! {
    static VIEW: OnceCell<(AsyncApp,WindowHandle<Gallery>)> = const {OnceCell::new()};
}

#[wasm_bindgen]
pub fn start(regular: Vec<u8>, medium: Vec<u8>, bold: Vec<u8>) {
    let platform = WebPlatform::new(false);
    Application::with_platform(Rc::new(platform)).run(move |cx: &mut App| {
        let fonts = [regular, medium, bold].map(Cow::Owned);
        if cx.text_system().add_fonts(fonts.into()).is_err() {
            return;
        }
        let opened = cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| Gallery::new("button", window, cx))
        });
        let app = cx.to_async();
        cx.spawn(async move |_| {
            if let Ok(view) = opened.await {
                VIEW.with(|state| {
                    let _ = state.set((app, view));
                });
            }
        })
        .detach();
    });
}

fn with_gallery(
    update: impl FnOnce(&mut Gallery, &mut Window, &mut Context<Gallery>) -> bool,
) -> bool {
    VIEW.with(|state| {
        let Some((app, view)) = state.get() else {
            return false;
        };
        app.update(|cx| view.update(cx, update).unwrap_or(false))
    })
}

#[wasm_bindgen]
pub fn configure(slug: &str, flags: u8, options: u32) -> bool {
    with_gallery(|gallery, window, cx| {
        let settings = Settings {
            theme: samples::preview_theme(flags & 1 != 0, flags & 2 != 0, options),
            disabled: flags & 4 != 0,
            reset: flags & 8 != 0,
            options,
        };
        gallery.configure(slug, settings, window, cx);
        true
    })
}

#[wasm_bindgen]
pub fn enter_preview() -> bool {
    with_gallery(|gallery, window, cx| {
        if gallery.disabled {
            return false;
        }
        if !gallery.popup.is_open() && !gallery.map.holds_focus() {
            window.focus(&gallery.boundary, cx);
        }
        true
    })
}

#[wasm_bindgen]
pub fn leave_preview() -> bool {
    with_gallery(|gallery, window, cx| {
        let modal = gallery.popup.is_open() && gallery.popup.is_modal();
        if modal || gallery.map.holds_focus() {
            return false;
        }
        if gallery.boundary.is_focused(window) || window.focused(cx).is_none() {
            window.blur(cx);
            return true;
        }
        false
    })
}

#[wasm_bindgen]
extern "C" {
    /// Opens the dialog for files of the browser.
    #[wasm_bindgen(js_namespace = window, js_name = pickFiles)]
    fn pick_files(types: &str);
}

/// GPUI has no dialog for files in a browser, so the page opens one when someone uses
/// the button that asks for files. Only that button keeps a press and changes nothing.
pub fn with_file_dialog(root: Div, cx: &mut Context<Gallery>) -> Div {
    let kept = Rc::new(Cell::new(false));
    let passed = kept.clone();
    root.capture_any_mouse_up(cx.listener(move |_, event: &MouseUpEvent, window, cx| {
        kept.set(true);
        let (kept, at) = (kept.clone(), event.position);
        cx.defer_in(window, move |s, window, cx| {
            if kept.take() {
                s.pick_files(Some(at), window, cx);
            }
        });
    }))
    .on_mouse_up(MouseButton::Left, move |_, _, _| passed.set(false))
    .capture_key_up(cx.listener(|s, event: &KeyUpEvent, window, cx| {
        let stroke = &event.keystroke;
        if !stroke.modifiers.modified() && ["enter", "space"].contains(&stroke.key.as_str()) {
            s.pick_files(None, window, cx);
        }
    }))
}

impl Gallery {
    /// `at` is where a pointer pressed. Without it a key did.
    fn pick_files(
        &mut self,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let attaches = self.slug == "composer"
            && match at {
                Some(at) => chats::attach_is_at(&self.chats, at, window),
                None => chats::attach_is_focused(&self.chats, window, cx),
            };
        match self.slug {
            "file-input" if self.media.input.focus_handle().is_focused(window) => {
                pick_files(samples::PHOTO_TYPES);
            }
            "composer" if attaches => {
                pick_files(samples::ATTACHMENT_TYPES);
            }
            _ => {}
        }
    }
}

/// Files that someone picked or dropped. Only these facts about them are here.
#[wasm_bindgen]
#[expect(
    clippy::needless_pass_by_value,
    reason = "what JavaScript hands over is owned"
)]
pub fn offer_files(names: Vec<String>, sizes: Vec<u32>, types: Vec<String>) -> bool {
    with_gallery(|gallery, _, cx| {
        gallery.media.dragging = false;
        cx.notify();
        let (rules, held) = match gallery.slug {
            "file-input" => (media::photo_rules(), gallery.media.files.files.len()),
            "composer" => (chats::attachments(), gallery.chats.files.files.len()),
            _ => return false,
        };
        if gallery.disabled {
            return false;
        }
        let facts = names.iter().zip(&sizes).zip(&types);
        let files: Vec<_> = facts
            .map(|((name, size), media_type)| File {
                name,
                size: Some(u64::from(*size)),
                media_type,
            })
            .collect();
        let mut chosen = Chosen::default();
        for (file, answer) in files.iter().zip(rules.check(&files, held)) {
            let name = file.name.to_owned().into();
            match answer {
                Ok(()) => chosen.files.push(Picked {
                    name,
                    size: file.size.unwrap_or_default(),
                    source: Source::Path(file.name.into()),
                }),
                Err(reason) => chosen.refused.push(Refused {
                    name,
                    reason,
                    words: rules.explain(reason).into(),
                }),
            }
        }
        if gallery.slug == "composer" {
            gallery.chats.refused = chats::add(&mut gallery.chats.files, &chosen);
        } else {
            gallery.add_photos(&chosen);
        }
        gallery.run_uploads(cx);
        true
    })
}

/// Whether the browser has files over the preview. Returns whether it takes them.
#[wasm_bindgen]
pub fn drag_files(over: bool) -> bool {
    with_gallery(|gallery, _, cx| {
        let takes = ["composer", "file-input"].contains(&gallery.slug) && !gallery.disabled;
        gallery.media.dragging = over && takes;
        cx.notify();
        takes
    })
}
