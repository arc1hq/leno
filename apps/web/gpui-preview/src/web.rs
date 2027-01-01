use super::{Gallery, Settings, samples};
use gpui::{App, Application, AsyncApp, Context, Window, WindowHandle, WindowOptions, prelude::*};
use gpui_platform_web::WebPlatform;
use std::{borrow::Cow, cell::OnceCell, rc::Rc};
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
