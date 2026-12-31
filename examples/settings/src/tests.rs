use super::*;
use leno_rune_ui::{dialog, popover};
use rune::{Env, Key, Runtime};

#[test]
fn editing_saving_and_discarding_share_one_draft() {
    let mut rt = Runtime::new(Settings::new(), view, (480., 340.), Env::default());
    rt.frame(0.);
    rt.click("autosave");
    rt.click("save");
    assert!(!rt.state.saved.autosave);
    rt.click("name");
    rt.paste("Atlas");
    rt.frame(0.);
    rt.key(Key::Enter.into());
    rt.frame(0.);
    assert_eq!(rt.state.saved.name, "Atlas");
    assert!(rt.state.saved.autosave);
    rt.click("autosave");
    rt.click("discard-trigger");
    assert!(rt.state.discard.is_open());
    rt.click("discard-close");
    assert!(!rt.state.autosave);
    rt.click("discard-trigger");
    rt.click("restore");
    rt.settle_all();
    rt.frame(0.);
    assert!(!rt.state.dirty());
    assert!(rt.state.autosave);
    assert_eq!(rt.presented_focus_key(), Some("name"));
}

#[test]
fn escape_only_dismisses_the_innermost_panel_and_returns_focus() {
    struct Panels {
        settings: Popup,
        help: Popup,
    }

    fn view(s: &Panels, _: &mut Cx<Panels>) -> El {
        let colors = theme(false);
        let help = Panel::new(
            colors,
            "Help",
            "Keyboard",
            "Press Escape to close this tip.",
            "Done",
        )
        .popover(&s.help, |s: &mut Panels| &mut s.help);
        let settings = Panel::new(
            colors,
            "Settings",
            "Settings",
            "Manage this project.",
            "Done",
        )
        .content(help)
        .dialog(&s.settings, |s: &mut Panels| &mut s.settings);
        overlay::root(col().w_full().h_full().center().child(settings))
    }
    let state = Panels {
        settings: dialog("settings"),
        help: popover("help"),
    };
    let mut rt = Runtime::new(state, view, (640., 480.), Env::default());
    rt.frame(0.);
    rt.click("settings-trigger");
    rt.click("help-trigger");
    assert!(rt.state.settings.is_open() && rt.state.help.is_open());
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
    for target in ["help-trigger", "settings-trigger"] {
        rt.key(Key::Escape.into());
        rt.frame(0.);
        rt.settle_all();
        rt.frame(0.);
        assert!(!rt.state.help.is_open());
        assert_eq!(rt.state.settings.is_open(), target == "help-trigger");
        assert_eq!(rt.presented_focus_key(), Some(target));
    }
}
