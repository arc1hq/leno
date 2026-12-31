import { highlight } from "./highlight.ts"

// The code that View code shows. `src/previews/code.ts` fills in the names that start with Chosen.
const methods = {
  none: "button",
  start: "button_with_icon",
  end: "button_with_trailing_icon",
}

function button(gpui: boolean, icon: keyof typeof methods) {
  const method = methods[icon]
  const glyph = icon !== "none"
  if (!gpui)
    return `use crate::ui::{ButtonKind, ButtonSize, Controls, Status, ${glyph ? "icons, " : ""}theme};
use rune::El;

pub fn button() -> El {
    let status = Status::ChosenStatus;
    Controls::new(theme(is_dark))
        .button_size(ButtonSize::ChosenSize)
        .status(status)
        .${method}(
            "continue", "Continue", ButtonKind::ChosenVariant,${glyph ? "\n            &icons::PLUS," : ""}
            |continued: &mut bool, _| *continued = true,
        )
}`
  return `use gpui::{Context, ${glyph ? "div, " : ""}prelude::*};
use crate::ui::{ButtonKind, ButtonSize, Controls, Status, theme};

#[derive(Default)]
pub struct Form { continued: bool }

impl Form {
    pub fn button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = Status::ChosenStatus;
        Controls::new(theme(is_dark))
            .button_size(ButtonSize::ChosenSize)
            .status(status)
            .${method}(
                "continue", "Continue", ButtonKind::ChosenVariant,${glyph ? '\n                div().child("+"),' : ""}
                cx.listener(|s, _, _, cx| {
                    s.continued = true;
                    cx.notify();
                }),
            )
    }
}`
}

function tabs(gpui: boolean) {
  const items = `Tabs::new("settings", "Settings")
        .variant(TabVariant::ChosenTabs)
        .orientation(Orientation::ChosenOrientation)
        .density(Density::ChosenDensity)
        .disabled(is_disabled)
        .tab("profile", "Profile")
        .tab("security", "Security")
        .tab("alerts", "Alerts")`
  const body = `match key {
        "security" => "Password and sign-in",
        "alerts" => "Email notifications",
        _ => "Name and photo",
    }`
  if (gpui)
    return `use gpui::{Context, SharedString, div, prelude::*};
use crate::ui::{Density, Orientation, TabVariant, Tabs, theme};

pub struct Settings { pub active: SharedString }

impl Settings {
    pub fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        ${items.replaceAll("\n", "\n    ")}
            .build(
                theme(is_dark),
                &self.active,
                |key| div().child(description(key)),
                cx.listener(|s, key, _, cx| {
                    s.active.clone_from(key);
                    cx.notify();
                }),
            )
    }
}

fn description(key: &str) -> &'static str {
    ${body}
}`
  return `use crate::ui::{Density, Orientation, TabVariant, Tabs, theme};
use rune::{El, text};

pub fn tabs(active: &str) -> El {
    ${items}
        .build(
            theme(is_dark),
            active,
            |key| text(description(key)),
            |s: &mut String, key, _| key.clone_into(s),
        )
}

fn description(key: &str) -> &'static str {
    ${body}
}`
}

export function playgroundTemplates(slug: string, gpui: boolean): Record<string, string> | undefined {
  if (slug === "button")
    return {
      none: highlight(button(gpui, "none"), "rust"),
      start: highlight(button(gpui, "start"), "rust"),
      end: highlight(button(gpui, "end"), "rust"),
    }
  if (slug === "tabs") return { none: highlight(tabs(gpui), "rust") }
}

function theme(custom: boolean) {
  return `use crate::ui::{Density, theme};
use crate::ui::theme::{RADIUS${custom ? ", Radii" : ""}};

let style = theme(is_dark)
    .with_density(Density::ChosenDensity)
    .with_radii(${custom ? "Radii { md: pixels, lg: pixels, ..RADIUS }" : "RADIUS"});`
}

export const themeTemplates = () => ({
  standard: highlight(theme(false), "rust"),
  custom: highlight(theme(true), "rust"),
})
