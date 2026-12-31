# Introduction

Leno provides headless Rust behaviors, framework bindings and styled controls for Rune and GPUI.

## How it fits together

The `leno` command copies styled components into your app, and the files are yours to edit. The behavior below them comes from crates, so fixes arrive with a normal update.

| Part | Responsibility |
| --- | --- |
| [Rune components](./components/rune) | Styled Rune controls, copied into your app |
| [GPUI components](./components/gpui) | Styled GPUI controls, copied into your app |
| [`leno-rune`](./api/leno_rune/index.html) | Rune input, focus and accessibility bindings |
| [`leno-gpui`](./api/leno_gpui/index.html) | GPUI input, focus and accessibility bindings |
| [`leno`](#first-behavior) | Headless behaviors and state machines |
| [`leno-theme`](#styling) | Color, typography, spacing and motion |

## Rune

[Set up your app](#installation/rune-apps), [build a settings form](#settings) or read the [Rune UI guide](#rune-ui).

## GPUI

[Set up your app](#installation/gpui-apps), [build a settings form](#gpui-settings) or read the [GPUI guide](#gpui-ui).

## Core

[`leno`](#installation/only-the-crates) has no dependencies. The [host](#host) supplies events, time and geometry, then applies the effects returned by each [behavior](#all-behaviors).
