use super::{Arrow, Axis, Nav, Orientation, Rove, step};
use crate::behavior::collection::{Collection, Item};

fn line(reach: &[bool]) -> Collection<'static, usize> {
    let items = reach.iter().enumerate();
    items.map(|(at, can)| Item::new(at).enabled(*can)).collect()
}

fn grouped(groups: &[&[bool]]) -> Collection<'static, usize> {
    let mut at = 0;
    groups.iter().fold(Collection::new(), |rows, group| {
        let start = at;
        at += group.len();
        let items = group.iter().enumerate();
        rows.group(items.map(move |(n, can)| Item::new(start + n).enabled(*can)))
    })
}

const LOOP: Rove = Rove {
    looping: true,
    page: 3,
};
const STOP: Rove = Rove {
    looping: false,
    page: 3,
};

type Case<'a> = (
    &'a Collection<'static, usize>,
    Option<usize>,
    Nav,
    Rove,
    Option<usize>,
);

#[test]
fn steps_skip_what_cannot_be_reached_wrap_when_looping_and_page_without_wrapping() {
    let all = line(&[true; 6]);
    let gaps = line(&[true, false, true, false]);
    let cases: [Case; 11] = [
        (&all, Some(5), Nav::Next, LOOP, Some(0)),
        (&all, Some(0), Nav::Previous, LOOP, Some(5)),
        (&all, Some(5), Nav::Next, STOP, None),
        (&gaps, Some(0), Nav::Next, LOOP, Some(2)),
        (&gaps, None, Nav::Next, LOOP, Some(0)),
        (&gaps, None, Nav::Previous, LOOP, Some(2)),
        (
            &line(&[false, true, true, false]),
            Some(2),
            Nav::First,
            LOOP,
            Some(1),
        ),
        (
            &line(&[false, true, true, false]),
            Some(1),
            Nav::Last,
            STOP,
            Some(2),
        ),
        (&all, Some(4), Nav::PageDown, LOOP, Some(5)),
        (&all, Some(2), Nav::PageUp, LOOP, Some(0)),
        (
            &line(&[true, true, true, false, true]),
            Some(0),
            Nav::PageDown,
            LOOP,
            Some(2),
        ),
    ];
    for (rows, at, nav, rove, next) in cases {
        assert_eq!(step(rows, at, nav, rove), next, "{nav:?} from {at:?}");
    }
}

#[test]
fn group_jumps_land_on_the_first_reachable_row_of_the_next_or_previous_group() {
    let rows = grouped(&[&[true, true], &[false, true, true], &[true]]);
    let cases = [
        (Some(0), Nav::NextGroup, LOOP, Some(3)),
        (Some(5), Nav::NextGroup, LOOP, Some(0)),
        (Some(5), Nav::NextGroup, STOP, None),
        (Some(4), Nav::PreviousGroup, LOOP, Some(0)),
        (Some(0), Nav::PreviousGroup, LOOP, Some(5)),
    ];
    for (at, nav, rove, next) in cases {
        assert_eq!(step(&rows, at, nav, rove), next, "{nav:?} from {at:?}");
    }
}

#[test]
fn both_axes_take_every_arrow_and_one_axis_leaves_the_other_to_the_window() {
    let cases = [
        (Axis::Both, Arrow::Up, Some(Nav::Previous)),
        (Axis::Both, Arrow::Right, Some(Nav::Next)),
        (
            Axis::One(Orientation::Vertical),
            Arrow::Down,
            Some(Nav::Next),
        ),
        (Axis::One(Orientation::Vertical), Arrow::Left, None),
        (Axis::One(Orientation::Horizontal), Arrow::Up, None),
    ];
    for (axis, arrow, nav) in cases {
        assert_eq!(axis.nav(arrow), nav, "{arrow:?} on {axis:?}");
    }
}

use super::{Effect, Field, Item as Member, Key, KeyEvent, Options, RovingFocus, roving_stop};

fn group() -> RovingFocus<char> {
    let mut group = RovingFocus::default();
    group.bind(Member::new('a', 1));
    group.bind(Member {
        focusable: false,
        ..Member::new('b', 2)
    });
    group.bind(Member {
        preferred: true,
        ..Member::new('c', 3)
    });
    group.bind(Member {
        disabled: true,
        ..Member::new('d', 4)
    });
    group
}

fn arrow(arrow: Arrow) -> KeyEvent {
    KeyEvent::new(Key::Arrow(arrow))
}

#[test]
fn a_single_claim_precedes_binding_then_the_current_rules_decide_the_stop() {
    let mut focus = RovingFocus::default();
    let a = Member {
        disabled: true,
        ..Member::new('a', 1)
    };
    let b = Member::new('b', 2);
    let c = Member {
        preferred: true,
        ..Member::new('c', 3)
    };
    assert_eq!(focus.tab_index(&a), -1);
    assert_eq!(focus.tab_index(&b), 0);
    assert_eq!(focus.tab_index(&c), -1);
    assert_eq!(focus.tab_index(&b), 0);
    focus.bind(a);
    focus.bind(b.clone());
    focus.bind(c);
    assert_eq!(focus.stop_of(&2), Some(&3));
    assert_eq!(focus.stop_for(|item| item.key == 'b'), Some(&'b'));
    assert_eq!(focus.stop_for(|item| item.key == 'z'), None);
    assert!(focus.after_bind(None).items_changed);
    assert_eq!(focus.stop(), Some(&'c'));
    focus.item_mut(&3).unwrap().disabled = true;
    assert!(!focus.after_bind(None).items_changed);
    assert_eq!(focus.stop(), Some(&'b'));
    focus.focused(&1);
    focus.check();
    assert_eq!(focus.stop(), Some(&'a'));
    focus.item_mut(&1).unwrap().focusable = false;
    focus.check();
    assert_eq!(focus.stop(), Some(&'b'));
    focus.reset();
    assert_eq!(focus.claim(&'a', false), -1);
    assert_eq!(focus.claim(&'c', true), 0);
    let mut items = [Member {
        disabled: true,
        ..Member::new('x', 1)
    }];
    assert_eq!(roving_stop(&items, None), Some(&'x'));
    items[0].focusable = false;
    assert_eq!(roving_stop(&items, Some(&'x')), None);
}

#[test]
fn a_group_without_memory_keeps_the_focused_stop_only_until_blur() {
    let mut focus = group();
    focus.options.remember = false;
    focus.focused(&4);
    focus.remember('a');
    assert_eq!(focus.stop(), Some(&'d'));
    focus.blurred(&4);
    assert_eq!(focus.stop(), Some(&'c'));
    assert_eq!(focus.focus(None, None), Some(Effect::Focus(3)));
    focus.options.remember = true;
    focus.remember('a');
    focus.check();
    assert_eq!(focus.stop(), Some(&'a'));
    focus.reset();
    focus.check();
    assert_eq!(focus.stop(), Some(&'c'));
}

#[test]
fn arrows_keep_disabled_items_skip_hidden_items_and_report_shift_even_at_edges() {
    let mut focus = group();
    assert_eq!(focus.keydown(arrow(Arrow::Left), &1), None);
    assert_eq!(focus.keydown(arrow(Arrow::Down), &2), None);
    let down = arrow(Arrow::Down);
    let moved = focus.keydown(down, &1).unwrap();
    assert_eq!(
        (moved.from, moved.key, moved.effect),
        ('a', 'c', Some(Effect::Focus(3)))
    );
    assert_eq!(focus.keydown(down, &3).unwrap().key, 'd');
    let mut shift = down;
    shift.modifiers.shift = true;
    let edge = focus.keydown(shift, &4).unwrap();
    assert_eq!((edge.from, edge.key, edge.effect), ('d', 'd', None));
    assert!(edge.shift);
    focus.options = Options {
        axis: Axis::Both,
        looping: true,
        remember: true,
    };
    assert_eq!(focus.keydown(down, &4).unwrap().key, 'a');
    let mut rtl = arrow(Arrow::Left);
    rtl.rtl = true;
    assert_eq!(focus.keydown(rtl, &1).unwrap().key, 'c');
    rtl.key = Key::Arrow(Arrow::Right);
    assert_eq!(focus.keydown(rtl, &1).unwrap().key, 'd');
    focus.reorder(|id| 4 - id);
    assert_eq!(
        focus.keydown(KeyEvent::new(Key::Home), &1).unwrap().key,
        'd'
    );
    assert_eq!(focus.keydown(KeyEvent::new(Key::End), &4).unwrap().key, 'a');
}

#[test]
fn shortcuts_are_left_to_the_host_and_custom_moves_see_the_focusable_order() {
    let mut focus = group();
    focus.focused(&1);
    let mut event = KeyEvent::new(Key::PageDown);
    event.modifiers.command = true;
    event.rtl = true;
    assert_eq!(focus.keydown(event, &1), None);
    let moved = focus
        .keydown_with(event, &1, |press, from, items| {
            assert!(press.rtl && press.modifiers.command);
            assert_eq!(from.key, 'a');
            assert_eq!(items.iter().map(|item| item.key).collect::<String>(), "acd");
            Some('e')
        })
        .unwrap();
    assert_eq!(moved.effect, Some(Effect::Reveal('e')));
    assert_eq!(focus.stop(), Some(&'e'));
    event.modifiers.alt = true;
    assert_eq!(focus.keydown_with(event, &1, |_, _, _| Some('f')), None);
    assert_eq!(focus.pending(), None);
    assert_eq!(focus.stop(), Some(&'a'));
    event.modifiers.alt = false;
    event.prevented = true;
    assert_eq!(focus.keydown_with(event, &1, |_, _, _| Some('f')), None);
}

fn waiting() -> RovingFocus<char> {
    let mut focus = group();
    focus.focused(&1);
    assert_eq!(focus.focus(Some('e'), Some(&1)), Some(Effect::Reveal('e')));
    focus
}

#[test]
fn a_virtual_move_temporarily_takes_the_stop_then_waits_while_the_list_remains_tabbable() {
    let mut focus = waiting();
    assert_eq!(focus.stop(), Some(&'e'));
    assert!(focus.needs_task());
    assert_eq!(focus.after_bind(Some(&1)).effect, None);
    assert_eq!(focus.next_task(Some(&1)), None);
    assert_eq!(focus.stop(), Some(&'a'));
    assert!(!focus.needs_task());
    assert_eq!(focus.pending(), Some(&'e'));
    focus.bind(Member::new('e', 5));
    assert_eq!(focus.after_bind(Some(&1)).effect, Some(Effect::Focus(5)));
    focus.focused(&5);
    assert_eq!(focus.stop(), Some(&'e'));
    assert_eq!(focus.pending(), None);
}

#[test]
fn pending_focus_survives_a_render_blur_and_retries_an_item_that_becomes_focusable() {
    let mut focus = group();
    focus.focused(&1);
    assert_eq!(focus.focus(Some('b'), Some(&1)), Some(Effect::Reveal('b')));
    focus.blurred(&1);
    focus.blur_settled(&1, true, None);
    assert_eq!(focus.after_bind(None).effect, None);
    focus.item_mut(&2).unwrap().focusable = true;
    assert_eq!(focus.after_bind(None).effect, Some(Effect::Focus(2)));
    assert_eq!(focus.focus_failed(&2, None), None);
    assert_eq!(focus.next_task(None), Some(Effect::Focus(2)));
    assert_eq!(focus.next_task(None), None);
    focus.focused(&2);
    assert_eq!(focus.stop(), Some(&'b'));
    assert_eq!(focus.focus(Some('d'), Some(&2)), Some(Effect::Focus(4)));
    assert_eq!(focus.focus_failed(&4, Some(&2)), Some(Effect::Reveal('d')));
    assert_eq!(focus.pending(), Some(&'d'));
}

#[test]
fn external_focus_press_late_blur_or_destruction_prevents_delayed_focus() {
    for interrupt in 0..7 {
        let mut focus = waiting();
        match interrupt {
            0 => focus.focused(&99),
            1 => focus.cancel(),
            2 => {
                focus.next_task(Some(&1));
                focus.blur_settled(&1, true, None);
            }
            3 => focus.destroy(),
            4 => {
                focus.keydown(KeyEvent::new(Key::Home), &1);
            }
            5 => {
                focus.focus(Some('a'), Some(&1));
            }
            _ => focus.focused(&3),
        }
        focus.bind(Member::new('e', 5));
        assert_eq!(focus.after_bind(None).effect, None);
        assert_eq!(focus.pending(), None);
        if interrupt == 6 {
            assert_eq!(focus.stop(), Some(&'c'));
        }
    }
}

#[test]
fn replacement_can_rekey_the_same_element_but_cannot_redirect_a_new_move() {
    let mut focus = group();
    focus.focused(&1);
    focus.unbind(&1, None);
    focus.bind(Member::new('z', 1));
    assert_eq!(focus.stop(), Some(&'z'));
    assert_eq!(focus.after_bind(None).effect, Some(Effect::Focus(1)));
    focus.focused(&1);
    focus.unbind(&1, Some(&1));
    focus.bind(Member::new('z', 6));
    assert_eq!(focus.after_bind(None).effect, Some(Effect::Focus(6)));
    let mut focus = waiting();
    focus.unbind(&1, Some(&1));
    focus.bind(Member::new('z', 1));
    focus.bind(Member::new('e', 5));
    assert_eq!(focus.after_bind(Some(&1)).effect, Some(Effect::Focus(5)));
}

#[test]
fn a_short_replacement_wait_can_either_supersede_or_resume_a_late_move() {
    for replace in [true, false] {
        let mut focus = waiting();
        focus.next_task(Some(&1));
        focus.unbind(&1, None);
        assert_eq!(focus.pending(), Some(&'a'));
        if replace {
            focus.bind(Member::new('a', 7));
            assert_eq!(focus.after_bind(None).effect, Some(Effect::Focus(7)));
            focus.focused(&7);
        }
        focus.next_task(None);
        focus.bind(Member::new('e', 5));
        assert_eq!(
            focus.after_bind(None).effect,
            (!replace).then_some(Effect::Focus(5))
        );
    }
}

#[test]
fn a_recreated_item_that_lost_focus_before_removal_never_takes_it_back() {
    let mut focus = group();
    focus.focused(&1);
    focus.blurred(&1);
    focus.unbind(&1, None);
    focus.bind(Member::new('a', 6));
    assert_eq!(focus.after_bind(None).effect, None);
}

#[test]
fn text_fields_release_arrows_at_the_corresponding_caret_boundary() {
    let mut field = Field {
        selection: Some((0, 0)),
        length: 5,
        ..Field::default()
    };
    assert!(!field.keeps_key(Key::Arrow(Arrow::Left)));
    assert!(field.keeps_key(Key::Arrow(Arrow::Right)));
    field.rtl = true;
    assert!(!field.keeps_key(Key::Arrow(Arrow::Right)));
    field.selection = Some((0, 5));
    assert!(field.keeps_key(Key::Arrow(Arrow::Left)));
    field.selection = None;
    assert!(!field.keeps_key(Key::Arrow(Arrow::Left)));
    assert!(field.keeps_key(Key::Home));
    assert!(!field.keeps_key(Key::Arrow(Arrow::Down)));
    field.uses_up_down = true;
    assert!(field.keeps_key(Key::Arrow(Arrow::Down)));
}

#[test]
fn hiding_the_last_focusable_item_releases_its_initial_claim() {
    let mut focus = RovingFocus::default();
    let mut item = Member::new('a', 1);
    assert_eq!(focus.tab_index(&item), 0);
    focus.bind(item.clone());
    focus.check();
    item.focusable = false;
    focus.item_mut(&1).unwrap().focusable = false;
    focus.check();
    assert_eq!(focus.stop(), None);
    assert_eq!(focus.tab_index(&item), -1);
}

#[test]
fn a_page_size_cannot_overflow_the_position() {
    let items = line(&[true; 3]);
    assert_eq!(
        step(
            &items,
            Some(1),
            Nav::PageDown,
            Rove {
                page: usize::MAX,
                ..STOP
            }
        ),
        Some(2)
    );
}
