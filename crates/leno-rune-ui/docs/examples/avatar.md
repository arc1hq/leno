Pass a picture once it has loaded. Until then the initials show.

```rust
use leno_rune_ui::{Avatar, AvatarSize, theme};
use rune::El;

fn profile(photo: Option<El>, online: bool) -> El {
    let style = theme(false);
    let avatar = Avatar::new(style, "Ada Lovelace")
        .size(AvatarSize::Lg)
        .image(photo);
    if online {
        avatar.badge(style.success, "Online").build()
    } else {
        avatar.build()
    }
}

let _ = profile(None, true);
```

### Group

```rust
use leno_rune_ui::{Avatar, AvatarGroup, theme};

let style = theme(false);
let people = ["Ada Lovelace", "Alan Turing", "Grace Hopper", "Barbara Liskov"];
let members = AvatarGroup::new(style, "Members")
    .max(3)
    .build(people.map(|name| Avatar::new(style, name)));
```
