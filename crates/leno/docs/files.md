# Files

Decide which files a field takes, say why it refuses the others, and show their sizes.

## Check chosen files

Describe what the field takes, then pass the name, size and media type of each file. Nothing here opens a file: the host looks these up after a dialog, a drop or a paste.

```rust
use leno::pattern::files::{File, Reason, Rules};

let rules = Rules::new()
    .accept("image/*, .pdf")
    .multiple()
    .max_files(3)
    .max_size(5_000_000);

let chosen = [
    File { name: "holiday.jpg", size: Some(2_400_000), media_type: "image/jpeg" },
    File { name: "notes.txt", size: Some(900), media_type: "text/plain" },
    File { name: "scan.pdf", size: Some(48_000_000), media_type: "" },
];
let held = 1;
assert_eq!(
    rules.check(&chosen, held),
    [Ok(()), Err(Reason::Type), Err(Reason::TooLarge)]
);
assert_eq!(rules.explain(Reason::TooLarge), "Larger than 5 MB");
```

A file without a size cannot be read: a folder, or a file that is gone.

`held` is the number of files already in the list. With `multiple`, new files join them and count towards `max_files`. Without it, a new file replaces the one held. A refused file never uses up a place, and the app keeps what it already holds.

An extension matches the name, whatever media type the system reports. When the media type is empty, common extensions stand in for it, so `image/*` takes `holiday.jpg` from a host that knows only paths.

## Answer while files are dragged

Show whether a drop would work before people let go.

```rust
use leno::pattern::files::{File, Fit, Reason, Rules};

let avatar = Rules::new().accept("image/*");
let photo = File { name: "me.png", size: Some(81_000), media_type: "" };
let notes = File { name: "notes.txt", size: Some(900), media_type: "" };

assert_eq!(avatar.fit(&[photo], 0), Fit::All);
assert_eq!(avatar.fit(&[photo, notes], 0), Fit::Some);
assert_eq!(avatar.fit(&[notes], 0), Fit::None(Reason::Type));
```

Some hosts reveal nothing about a drag until the drop. Pass no files then: the answer is `Fit::All`, and `check` decides after the drop.

## Show a size

```rust
use leno::pattern::files::format_size;

assert_eq!(format_size(1_536), "1.5 kB");
assert_eq!(format_size(999_999), "1 MB");
```

| API | Meaning |
| --- | --- |
| `Rules::check` | One answer for each file, in order. |
| `Rules::fit` | Whether all, some or none of the dragged files would be taken. |
| `Rules::room` | How many more files fit. |
| `Rules::explain` | An English sentence for a reason. Match on `Reason` to translate. |
| `media_type`, `extensions` | Translate between common extensions and media types, for dialogs that filter by extension. |

Keep uploading, progress and retries in the app. Check files again on the server: names and media types are only what the sender claims.
