//! Uploads for the previews of file fields. Nothing leaves the page: a clock moves them.

/// How often an upload moves, in seconds, and how far.
pub const TICK: f64 = 0.2;
const STEP: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Done,
    Runs(u8),
    Failed,
}

#[derive(Clone, Debug)]
pub struct Upload<Image> {
    pub key: String,
    pub name: String,
    pub size: u64,
    pub image: Option<Image>,
    pub stage: Stage,
}

#[derive(Clone, Debug)]
pub struct Uploads<Image> {
    pub files: Vec<Upload<Image>>,
    next: u32,
    /// Someone added, removed or retried a file.
    touched: bool,
}

impl<Image> Uploads<Image> {
    pub fn new(files: impl IntoIterator<Item = (&'static str, u64, Option<Image>, Stage)>) -> Self {
        let mut uploads = Self {
            files: Vec::new(),
            next: 0,
            touched: false,
        };
        for (name, size, image, stage) in files {
            uploads.push(name.into(), size, image, stage);
        }
        uploads
    }

    fn push(&mut self, name: String, size: u64, image: Option<Image>, stage: Stage) {
        self.files.push(Upload {
            key: format!("file-{}", self.next),
            name,
            size,
            image,
            stage,
        });
        self.next += 1;
    }

    pub fn add(&mut self, name: String, size: u64, image: Option<Image>) {
        self.push(name, size, image, Stage::Runs(0));
        self.touched = true;
    }

    pub fn remove(&mut self, key: &str) {
        self.files.retain(|file| file.key != key);
        self.touched = true;
    }

    pub fn retry(&mut self, key: &str) {
        for file in self.files.iter_mut().filter(|file| file.key == key) {
            file.stage = Stage::Runs(0);
        }
        self.touched = true;
    }

    /// What to do about a failed file, which holds a message back. Empty without one.
    pub fn advice(&self) -> String {
        let failed = self.files.iter().find(|file| file.stage == Stage::Failed);
        failed.map_or_else(String::new, |file| {
            format!("Retry or remove {} to send.", file.name)
        })
    }

    /// Whether the clock should run. Without motion the first files wait until someone
    /// does something, so that the preview rests.
    pub fn runs(&self, motion: bool) -> bool {
        let mut stages = self.files.iter().map(|file| file.stage);
        (motion || self.touched) && stages.any(|stage| matches!(stage, Stage::Runs(_)))
    }

    /// Move each upload on by one tick.
    pub fn tick(&mut self) {
        for file in &mut self.files {
            if let Stage::Runs(done) = file.stage {
                file.stage = match done.saturating_add(STEP) {
                    100.. => Stage::Done,
                    more => Stage::Runs(more),
                };
            }
        }
    }
}

#[test]
fn an_upload_ends_and_a_failed_one_runs_again() {
    let first = [
        ("a.png", 10, None, Stage::Runs(60)),
        ("b.png", 10, None, Stage::Failed),
    ];
    let mut uploads = Uploads::<()>::new(first);
    assert!(uploads.runs(true) && !uploads.runs(false));
    for _ in 0..5 {
        uploads.tick();
    }
    assert_eq!(uploads.files[0].stage, Stage::Done);
    assert!(!uploads.runs(true));
    assert_eq!(uploads.advice(), "Retry or remove b.png to send.");
    uploads.retry("file-1");
    assert_eq!(uploads.files[1].stage, Stage::Runs(0));
    assert!(uploads.runs(false));
    assert_eq!(uploads.advice(), "");
    uploads.add("c.png".into(), 5, None);
    uploads.remove("file-1");
    assert_eq!(uploads.files[1].key, "file-2");
}
