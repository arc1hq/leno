use crate::{State, fields::field_width, samples};
use leno_rune_ui::{
    Avatar, AvatarGroup, AvatarSize, Badge, BadgeKind, Kbd, Meter, ScrollArea, Separator, Skeleton,
    Spinner, icons, label,
    theme::{SPACE, TYPE},
};
use rune::{El, col, row};

#[cfg(test)]
mod tests;

pub fn separator(s: &State) -> El {
    let t = &s.theme;
    let (title, text) = samples::SEPARATOR;
    let links = samples::LINKS
        .into_iter()
        .enumerate()
        .flat_map(|(at, link)| {
            let line = (at > 0).then(|| Separator::vertical(*t).build());
            line.into_iter().chain([label(link, TYPE.input, t.ink)])
        });
    col()
        .w_full()
        .max_w(field_width(s))
        .gap(SPACE.card)
        .child(
            col()
                .gap(SPACE.tight)
                .child(label(title, TYPE.action, t.ink))
                .child(label(text, TYPE.input, t.muted)),
        )
        .child(Separator::horizontal(*t).build())
        .child(row().gap(SPACE.card).children(links))
}

pub fn badge(s: &State) -> El {
    let kinds = [
        BadgeKind::Primary,
        BadgeKind::Secondary,
        BadgeKind::Outline,
        BadgeKind::Info,
        BadgeKind::Success,
        BadgeKind::Warning,
        BadgeKind::Danger,
    ];
    row()
        .flex_wrap()
        .justify_center()
        .max_w(field_width(s))
        .gap(SPACE.stack)
        .children(kinds.into_iter().zip(samples::BADGES).map(|(kind, text)| {
            let badge = Badge::new(s.theme, text).kind(kind);
            if kind == BadgeKind::Success {
                badge.icon(&icons::CHECK).build()
            } else {
                badge.build()
            }
        }))
}

pub fn kbd(s: &State) -> El {
    col()
        .w(240.)
        .gap(SPACE.group)
        .children(samples::SHORTCUTS.map(|(name, keys)| {
            row()
                .center_y()
                .justify_between()
                .child(label(name, TYPE.input, s.theme.ink))
                .child(Kbd::new(s.theme, keys).build())
        }))
}

pub fn spinner(s: &State) -> El {
    row()
        .center_y()
        .gap(SPACE.section)
        .child(
            row()
                .center_y()
                .gap(SPACE.stack)
                .child(
                    Spinner::new(s.theme)
                        .label(samples::LOADING)
                        .build("loading"),
                )
                .child(label(samples::LOADING, TYPE.input, s.theme.ink).a11y_hidden()),
        )
        .child(Spinner::new(s.theme).size(24.).build("large"))
}

pub fn skeleton(s: &State) -> El {
    let lines = Skeleton::text(s.theme, 2).build("lines");
    col()
        .w(260.)
        .gap(SPACE.card)
        .child(
            row()
                .center_y()
                .gap(SPACE.group)
                .child(Skeleton::circle(s.theme, 40.).build("circle"))
                .child(col().grow(1.).min_w(0.).child(lines)),
        )
        .child(Skeleton::block(s.theme, 96.).build("block"))
}

pub fn avatar(s: &State) -> El {
    let t = s.theme;
    let sizes = [AvatarSize::Sm, AvatarSize::Md, AvatarSize::Lg];
    let singles = sizes.into_iter().zip(samples::PEOPLE).map(|(size, name)| {
        let avatar = Avatar::new(t, name).size(size);
        if size == AvatarSize::Md {
            avatar.badge(t.success, "Online").build()
        } else {
            avatar.build()
        }
    });
    let people = samples::PEOPLE.map(|name| Avatar::new(t, name));
    col()
        .items_center()
        .gap(SPACE.section)
        .child(row().center_y().gap(SPACE.group).children(singles))
        .child(AvatarGroup::new(t, "Members").max(3).build(people))
}

pub fn meter(s: &State) -> El {
    let t = s.theme;
    col()
        .w_full()
        .max_w(field_width(s))
        .gap(SPACE.section)
        .child(
            Meter::new(t, "Storage", samples::STORAGE)
                .range(0., 512.)
                .label(true)
                .format(&samples::storage_text)
                .build(),
        )
        .child(
            Meter::new(t, "Battery", 18.)
                .label(true)
                .style_bar(&|bar| bar.fill(t.warning))
                .build(),
        )
}

pub fn scroll_area(s: &State) -> El {
    let t = s.theme;
    let cities = col()
        .padding(SPACE.group)
        .gap(SPACE.stack)
        .children(samples::CITIES.map(|city| label(city, TYPE.input, t.ink)));
    ScrollArea::new(t)
        .label("Cities")
        .build("cities", &s.cities, cities)
        .size(220., 180.)
        .radius(t.radii.lg)
        .fill(t.surface)
        .border(1., t.border)
}
