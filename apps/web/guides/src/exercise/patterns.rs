use super::{Exercise, demo};
use leno::Ms;
use leno::behavior::roving::{Arrow, Nav};
use leno::behavior::{reorder, spans::board as span_board};
use leno::pattern::{board, canvas, carousel, files, pagination, rating, stepper, timeline};
use leno::util::color::{Color, Format};

pub(super) fn example(module: &str) -> Option<Exercise> {
    Some(match module {
        "board" => board(),
        "canvas" => canvas(),
        "carousel" => carousel(),
        "color" => color(),
        "composer" => composer(),
        "files" => files(),
        "image_cropper" => image_cropper(),
        "pagination" => pagination(),
        "rating" => rating(),
        "spans::board" => span_board(),
        "stepper" => stepper(),
        "timeline" => timeline(),
        _ => return None,
    })
}

fn board() -> Exercise {
    use board::{Board, Event, transfer_message};
    let mut saved = vec![("To do", vec!["Draft", "Review"]), ("Done", vec![])];
    let mut tasks = Board::new();
    tasks.sync(saved.clone(), vec![], Ms(0));
    tasks.focus();
    demo(
        "Space picks the current card up and drops it. Arrows move it while it is held.",
        &["Space", "Left", "Right", "Down", "Escape"],
        move |i| {
            use reorder::Key;
            let key = [Key::Space, Key::Left, Key::Right, Key::Down, Key::Escape][i];
            let (_, events) = tasks.key(key, Ms(0));
            let mut said = None;
            for event in events {
                match event {
                    Event::Move(change) => saved = change.value,
                    Event::Say(message) => {
                        let card = message.key;
                        said = Some(transfer_message(&message, card, message.place.to));
                    }
                    Event::Show(_) | Event::Open(_) => {}
                }
            }
            tasks.sync(saved.clone(), vec![], Ms(0));
            said.unwrap_or_else(|| format!("Current card · {}", tasks.current().unwrap_or(&"None")))
        },
    )
}

fn canvas() -> Exercise {
    use canvas::{Canvas, Change, Input, Item, Key, Modifiers, Scene};
    let mut items = [
        Item::<&str>::new("note", "Note", [0., 0., 120., 60.]),
        Item::new("photo", "Photo", [200., 0., 120., 60.]),
    ];
    let mut surface = Canvas::new();
    surface.on(
        Input::Surface([0., 0., 640., 360.]),
        &Scene {
            items: &items,
            joins: &|_, _| false,
        },
    );
    surface.select(["note"]);
    demo(
        "Arrows select the nearest item. With Alt they move the selected one.",
        &["Left", "Right", "Alt + ←", "Alt + →"],
        move |i| {
            let key = Key::Arrow(if i % 2 == 0 {
                Arrow::Left
            } else {
                Arrow::Right
            });
            let modifiers = Modifiers {
                alt: i > 1,
                ..Modifiers::default()
            };
            let scene = Scene {
                items: &items,
                joins: &|_, _| false,
            };
            for change in surface.on(Input::Key(key, modifiers), &scene).changes {
                let Change::Move(moved) = change else {
                    continue;
                };
                for (key, [x, y]) in moved {
                    if let Some(item) = items.iter_mut().find(|item| item.key == key) {
                        item.rect[0] = x;
                        item.rect[1] = y;
                    }
                }
            }
            let current = surface.current();
            items
                .iter()
                .find(|item| Some(&item.key) == current)
                .map_or_else(
                    || "Nothing selected".to_owned(),
                    |item| format!("{} · x {:.0}", item.name, item.rect[0]),
                )
        },
    )
}

fn carousel() -> Exercise {
    use carousel::Pages;
    let mut page = 0;
    demo(
        "Turn seven slides that show three at a time. The last page fills up with earlier slides.",
        &["Previous", "Next", "Last"],
        move |i| {
            let pages = Pages::new(7).view(3);
            let to = pages.to(page, [Nav::Previous, Nav::Next, Nav::Last][i]);
            page = to.unwrap_or(page);
            let end = if to.is_none() { " · End" } else { "" };
            pages.describe(page) + end
        },
    )
}

fn color() -> Exercise {
    let mut color = Color::packed(0x3b_82_f6);
    demo(
        "Drain the color and bring it back. The gray remembers its hue.",
        &["Gray", "Colorful", "Turn hue"],
        move |i| {
            color = match i {
                0 => color.with_saturation(0.),
                1 => color.with_saturation(0.76),
                _ => color.with_hue((color.hue() + 60.) % 360.),
            };
            format!(
                "{} · Hue {:.0}° · Contrast on white {:.1}",
                color.format(Format::Hex),
                color.hue(),
                color.contrast(Color::WHITE)
            )
        },
    )
}

fn files() -> Exercise {
    use files::{File, Rules, format_size};
    let rules = Rules::new().accept("image/*, .pdf").max_size(5_000_000);
    demo(
        "Offer a file to a field for images and PDFs of up to 5 MB.",
        &["holiday.jpg", "notes.txt", "scan.pdf"],
        move |i| {
            let file = File {
                name: ["holiday.jpg", "notes.txt", "scan.pdf"][i],
                size: Some([2_400_000, 900, 48_000_000][i]),
                media_type: "",
            };
            let answer = match rules.check(&[file], 0).first() {
                Some(Err(reason)) => rules.explain(*reason),
                _ => "Accepted".to_owned(),
            };
            format!("{} · {answer}", format_size(file.size.unwrap_or_default()))
        },
    )
}

fn pagination() -> Exercise {
    use pagination::{Count, Item, Pages};
    let mut page = 1;
    demo(
        "Move through 20 pages. The row always has seven places.",
        &["Previous", "Next", "Page 10"],
        move |i| {
            let pages = Pages::new(page, Count::Known(20));
            let to = match i {
                0 => pages.previous(),
                1 => pages.next(),
                _ => pages.press(10),
            };
            page = to.unwrap_or(page);
            Pages::new(page, Count::Known(20))
                .items()
                .iter()
                .map(|item| match item {
                    Item::Page(number) if *number == page => format!("[{number}]"),
                    Item::Page(number) => number.to_string(),
                    Item::GapBefore | Item::GapAfter => "…".to_owned(),
                    Item::Room => "·".to_owned(),
                })
                .collect::<Vec<_>>()
                .join(" ")
        },
    )
}

fn rating() -> Exercise {
    use rating::{Input, Key, Rating, Row, Scale, value_text};
    let mut stars = Rating::new(Scale::new(5).half(true));
    let mut score = Some(2.);
    demo(
        "Preview a score under the pointer. Only a press or a key changes the saved one.",
        &["Hover 3.5", "Press", "Leave", "Less", "More"],
        move |i| {
            let at = [65., 10.];
            let row = Row {
                bounds: [0., 0., 100., 20.],
                rtl: false,
            };
            let inputs = match i {
                0 => vec![Input::Hover { at, row }],
                1 => vec![Input::Down { at, row }, Input::Up(at)],
                2 => vec![Input::Leave],
                3 => vec![Input::Key(Key::Less)],
                _ => vec![Input::Key(Key::More)],
            };
            for input in inputs {
                if let Some(change) = stars.on(input, score) {
                    score = change.score;
                }
            }
            format!(
                "Showing {} · Saved {}",
                stars.shown(score),
                value_text(score, 5)
            )
        },
    )
}

fn span_board() -> Exercise {
    use leno::behavior::spans::{Options, Span};
    use span_board::{Board, Effect, Key, Sheet};
    const DAYS: [&str; 3] = ["Monday", "Tuesday", "Wednesday"];
    let mut week = vec![Span::new("Deploy", "week", 1380., 1500.)];
    let sheets = [Sheet::new(
        Options {
            max: 3. * 1440.,
            step: 60.,
            fold: 3,
            ..Options::default()
        },
        "week",
    )];
    let mut board = Board::default();
    board.sync(&sheets, &week);
    board.measure(0, [300., 1440.]);
    board.enter(None);
    demo(
        "Deploy runs over midnight. Pick it up, move it by an hour or a day, and drop it.",
        &["Space", "Down", "Right", "Left", "Escape"],
        move |i| {
            let arrow = |arrow| Key::Arrow {
                arrow,
                shift: false,
            };
            let key = match i {
                0 => Key::Space,
                1 => arrow(Arrow::Down),
                2 => arrow(Arrow::Right),
                3 => arrow(Arrow::Left),
                _ => Key::Escape,
            };
            let mut effects = board.key(key).unwrap_or_default();
            if let Some(Effect::Ask(change)) = effects.first() {
                week = vec![change.span.clone()];
                effects = board.settle(Ok(()));
            }
            board.sync(&sheets, &week);
            let said = effects.iter().find_map(|effect| match effect {
                Effect::Say(notice, span) => {
                    let day = DAYS
                        .iter()
                        .zip(1_u8..)
                        .find(|(_, next)| span.start < f64::from(*next) * 1440.)
                        .map_or("", |(day, _)| day);
                    let hour = (span.start % 1440. / 60.).floor();
                    Some(notice.message(&format!("{}, {day} {hour}:00", span.id)))
                }
                Effect::Ask(_) | Effect::Open(_) | Effect::Reveal(..) => None,
            });
            said.unwrap_or_else(|| "Press Space to pick it up".to_owned())
        },
    )
}

fn stepper() -> Exercise {
    use stepper::{Step, Stepper, state_text};
    const STEPS: [&str; 4] = ["Cart", "Address", "Payment", "Review"];
    let mut current = "Cart";
    demo(
        "Go back to any step, but only forward to the next one.",
        &STEPS,
        move |i| {
            let stepper = Stepper::new(STEPS.map(Step::new), &current);
            let Some(to) = stepper.press(i) else {
                return stepper.state(i).map_or_else(String::new, |state| {
                    format!("{} · {}", STEPS[i], state_text(state))
                });
            };
            current = to;
            let next = Stepper::new(STEPS.map(Step::new), &current);
            format!(
                "At {current} · Next is {}",
                next.next().unwrap_or(&"the end")
            )
        },
    )
}

fn timeline() -> Exercise {
    use timeline::{Line, places};
    let mut pending = false;
    let mut days = vec![Some("Today"), Some("Today"), Some("Yesterday")];
    demo(
        "Events that share a day share its heading. The line stops before the next one.",
        &["Add to yesterday", "Last is pending", "Last is done"],
        move |i| {
            match i {
                0 if days.len() < 6 => days.push(Some("Yesterday")),
                0 => {}
                _ => pending = i == 1,
            }
            places(days.iter().copied(), pending)
                .iter()
                .zip(&days)
                .map(|(place, day)| {
                    let heading = day.filter(|_| place.heading).unwrap_or_default();
                    let line = match place.line {
                        Line::None => "○ ",
                        Line::Solid => "○─",
                        Line::Pending => "○┄",
                    };
                    format!("{heading}{}{line}", if place.heading { " " } else { "" })
                })
                .collect::<Vec<_>>()
                .concat()
        },
    )
}

fn composer() -> Exercise {
    use leno::pattern::composer::{Draft, Press, Upload};
    let (mut text, mut files, mut answering) = ("", Vec::new(), false);
    demo(
        "Attach a file and try to send while it uploads. The same button then stops the answer.",
        &["Type", "Attach", "Finish upload", "Press the button"],
        move |i| {
            match i {
                0 => text = "See the plan",
                1 => files.push(Upload::Running),
                2 => files.fill(Upload::Done),
                _ => {
                    let draft = Draft {
                        text,
                        files: &files,
                        answering,
                        ..Draft::default()
                    };
                    match draft.press(1) {
                        Some(Press::Send) => {
                            (text, answering) = ("", true);
                            files.clear();
                        }
                        Some(Press::Stop) => answering = false,
                        None => {}
                    }
                }
            }
            let draft = Draft {
                text,
                files: &files,
                answering,
                ..Draft::default()
            };
            match draft.check() {
                Ok(()) => "Ready to send".to_owned(),
                Err(refusal) => refusal.explain().unwrap_or("Nothing to send").to_owned(),
            }
        },
    )
}

fn image_cropper() -> Exercise {
    use leno::pattern::image_cropper::{Cropper, Input, Options, Zoom};
    let options = Options {
        aspect: Some(1.),
        ..Options::new([2000, 1000])
    };
    let mut crop = options.largest();
    let mut cropper = Cropper::new(options);
    cropper.on(Input::Surface([0., 0., 400., 200.]), crop);
    demo(
        "The frame stays in place while the image zooms under it, so the crop gets smaller.",
        &["Zoom in", "Zoom out", "Whole image"],
        move |i| {
            let zoom = [Zoom::In, Zoom::Out, Zoom::Whole][i];
            if let Some(change) = cropper.on(Input::Zoom(zoom), crop).change {
                crop = change.crop;
            }
            format!(
                "{} × {} pixels at {}, {}",
                crop.width, crop.height, crop.x, crop.y
            )
        },
    )
}
