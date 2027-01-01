// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/files.md")]

#[cfg(test)]
mod tests;

/// The media types files with a common extension arrive with, the usual one first.
///
/// Windows reports CSV files as Excel files, and ZIP files have two names.
const TYPES: &[(&str, &[&str])] = &[
    (".avif", &["image/avif"]),
    (".csv", &["text/csv", "application/vnd.ms-excel"]),
    (".gif", &["image/gif"]),
    (".heic", &["image/heic"]),
    (".htm", &["text/html"]),
    (".html", &["text/html"]),
    (".jpeg", &["image/jpeg"]),
    (".jpg", &["image/jpeg"]),
    (".json", &["application/json"]),
    (".m4a", &["audio/mp4", "audio/x-m4a"]),
    (".md", &["text/markdown", "text/x-markdown"]),
    (".mov", &["video/quicktime"]),
    (".mp3", &["audio/mpeg"]),
    (".mp4", &["video/mp4"]),
    (".pdf", &["application/pdf"]),
    (".png", &["image/png"]),
    (".svg", &["image/svg+xml"]),
    (".tif", &["image/tiff"]),
    (".tiff", &["image/tiff"]),
    (".txt", &["text/plain"]),
    (".wav", &["audio/wav", "audio/x-wav"]),
    (".webm", &["video/webm"]),
    (".webp", &["image/webp"]),
    (".zip", &["application/zip", "application/x-zip-compressed"]),
];

const UNITS: [&str; 5] = ["bytes", "kB", "MB", "GB", "TB"];

/// What the rules read of a file. The host looks these up and passes them in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct File<'a> {
    /// The name with its extension, without folders.
    pub name: &'a str,
    /// The size in bytes. `None` when it cannot be read: a folder, or a file that is gone.
    pub size: Option<u64>,
    /// The media type, like `image/png`. Empty when the host does not know it: the
    /// extension then stands in for it.
    pub media_type: &'a str,
}

/// Why a file is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// It is a folder, or the host cannot read it.
    Unreadable,
    /// It matches nothing in the accepted types.
    Type,
    TooLarge,
    TooSmall,
    /// The list is full, or this field takes a single file.
    TooMany,
}

/// Whether the files someone is dragging would be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    All,
    /// Some would be taken and the rest refused.
    Some,
    /// Every one would be refused, for this reason.
    None(Reason),
}

/// Which files a field takes. The default takes one file of any type and size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    accept: Vec<String>,
    multiple: bool,
    max_files: Option<usize>,
    min_size: u64,
    max_size: Option<u64>,
}

impl Rules {
    pub fn new() -> Rules {
        Rules::default()
    }

    /// The types to take, separated by commas: extensions (`.pdf`), media types
    /// (`image/png`) and groups of them (`image/*`). Empty takes every type.
    #[must_use]
    pub fn accept(mut self, types: &str) -> Rules {
        self.accept = types
            .split(',')
            .map(|token| token.trim().to_lowercase())
            .filter(|token| !token.is_empty())
            .collect();
        self
    }

    /// Takes several files, and new ones join the ones already held.
    /// Without it a new file replaces the one held.
    #[must_use]
    pub fn multiple(mut self) -> Rules {
        self.multiple = true;
        self
    }

    /// The most files to hold at once.
    #[must_use]
    pub fn max_files(mut self, count: usize) -> Rules {
        self.max_files = Some(count);
        self
    }

    /// The largest size to take, in bytes.
    #[must_use]
    pub fn max_size(mut self, bytes: u64) -> Rules {
        self.max_size = Some(bytes);
        self
    }

    /// The smallest size to take, in bytes.
    #[must_use]
    pub fn min_size(mut self, bytes: u64) -> Rules {
        self.min_size = bytes;
        self
    }

    pub fn is_multiple(&self) -> bool {
        self.multiple
    }

    /// The accepted types, lowercase and trimmed. Empty means every type.
    pub fn accepted_types(&self) -> &[String] {
        &self.accept
    }

    /// How many more files fit when `held` are there already.
    pub fn room(&self, held: usize) -> usize {
        let most = self.max_files.unwrap_or(usize::MAX);
        if self.multiple {
            most.saturating_sub(held)
        } else {
            most.min(1)
        }
    }

    /// Decides each file in order. The first ones that pass the other rules take the room
    /// that is left, so a refused file never uses up a place.
    pub fn check(&self, files: &[File<'_>], held: usize) -> Vec<Result<(), Reason>> {
        let mut room = self.room(held);
        files
            .iter()
            .map(|file| {
                self.alone(file)?;
                room = room.checked_sub(1).ok_or(Reason::TooMany)?;
                Ok(())
            })
            .collect()
    }

    /// Whether files being dragged would be taken if they were dropped now.
    pub fn fit(&self, files: &[File<'_>], held: usize) -> Fit {
        let checked = self.check(files, held);
        let first = checked.iter().find_map(|file| file.err());
        match first {
            None => Fit::All,
            Some(_) if checked.iter().any(Result::is_ok) => Fit::Some,
            Some(reason) => Fit::None(reason),
        }
    }

    /// Says in English why a file is refused, with the limit it broke.
    /// Match on [`Reason`] for your own words.
    pub fn explain(&self, reason: Reason) -> String {
        match reason {
            Reason::Unreadable => "This can’t be read as a file".to_owned(),
            Reason::Type => "This file type isn’t accepted".to_owned(),
            Reason::TooLarge => match self.max_size {
                Some(most) => format!("Larger than {}", format_size(most)),
                None => "Too large".to_owned(),
            },
            Reason::TooSmall => format!("Smaller than {}", format_size(self.min_size)),
            Reason::TooMany => match (self.multiple, self.max_files) {
                (_, Some(0)) => "No files can be added".to_owned(),
                (false, _) | (true, Some(1)) => "Only one file can be added".to_owned(),
                (true, Some(most)) => format!("Only {most} files can be added"),
                (true, None) => "Too many files".to_owned(),
            },
        }
    }

    fn alone(&self, file: &File<'_>) -> Result<(), Reason> {
        let size = file.size.ok_or(Reason::Unreadable)?;
        if !self.takes_type(file) {
            Err(Reason::Type)
        } else if self.max_size.is_some_and(|most| size > most) {
            Err(Reason::TooLarge)
        } else if size < self.min_size {
            Err(Reason::TooSmall)
        } else {
            Ok(())
        }
    }

    fn takes_type(&self, file: &File<'_>) -> bool {
        if self.accept.is_empty() {
            return true;
        }
        let name = file.name.to_lowercase();
        // "text/csv; charset=utf-8" is a text/csv.
        let essence = file.media_type.split(';').next().unwrap_or_default();
        let essence = essence.trim().to_lowercase();
        let media_type = if essence.is_empty() {
            media_type(&name).unwrap_or_default()
        } else {
            &essence
        };
        self.accept.iter().any(|token| {
            if token.starts_with('.') {
                name.ends_with(token)
            } else {
                matches_type(media_type, token)
            }
        })
    }
}

fn matches_type(media_type: &str, token: &str) -> bool {
    match token.strip_suffix('*') {
        Some("" | "*/") => true,
        Some(group) => group.ends_with('/') && media_type.starts_with(group),
        None => media_type == token,
    }
}

/// The usual media type of a file with this name, if its extension is a common one.
///
/// For hosts that know only names, like a dragged path.
pub fn media_type(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    TYPES
        .iter()
        .find(|(extension, _)| name.ends_with(extension))
        .and_then(|(_, types)| types.first().copied())
}

/// The extensions, with their dot, that files of an accepted type usually have.
///
/// A system dialog filters by extension: give it these for each of
/// [`Rules::accepted_types`]. Empty when the type is unknown, or takes every file.
pub fn extensions(accepted_type: &str) -> Vec<&str> {
    if accepted_type.starts_with('.') {
        return vec![accepted_type];
    }
    if matches!(accepted_type, "*" | "*/*") {
        return Vec::new();
    }
    TYPES
        .iter()
        .filter(|(_, types)| types.iter().any(|known| matches_type(known, accepted_type)))
        .map(|(extension, _)| *extension)
        .collect()
}

/// A file size for people: 1,536 bytes reads "1.5 kB". A thousand bytes make a kilobyte.
#[expect(
    clippy::cast_precision_loss,
    reason = "a size is shown with two digits after rounding"
)]
pub fn format_size(bytes: u64) -> String {
    if bytes < 1000 {
        return if bytes == 1 {
            "1 byte".to_owned()
        } else {
            format!("{bytes} bytes")
        };
    }
    let mut value = bytes as f64;
    let mut unit = UNITS[0];
    for larger in &UNITS[1..] {
        // What rounds up to a thousand reads as one of the next unit.
        if value.round() < 1000.0 {
            break;
        }
        value /= 1000.0;
        unit = larger;
    }
    let tenths = (value * 10.0).round() / 10.0;
    if value < 10.0 && tenths.fract() != 0.0 {
        format!("{tenths:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}
