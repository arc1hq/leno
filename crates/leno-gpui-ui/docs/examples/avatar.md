The initials show until there is a picture, and again if it fails to load.

```rust
use gpui::{IntoElement, SharedUri};
use leno_gpui_ui::{Avatar, AvatarSize, theme};

fn profile(photo: Option<SharedUri>, online: bool) -> impl IntoElement {
    let style = theme(false);
    let mut avatar = Avatar::new(style, "Ada Lovelace").size(AvatarSize::Lg);
    if let Some(photo) = photo {
        avatar = avatar.image(photo);
    }
    if online {
        avatar = avatar.badge(style.success, "Online");
    }
    avatar.build()
}
```

### Group

```rust
use gpui::IntoElement;
use leno_gpui_ui::{Avatar, AvatarGroup, theme};

fn members(names: &[String]) -> impl IntoElement {
    let style = theme(false);
    let people = names.iter().map(|name| Avatar::new(style, name.clone()));
    AvatarGroup::new(style, "Members").max(3).build(people)
}
```
