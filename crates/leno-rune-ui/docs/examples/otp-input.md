The code is one text field, so paste, autofill and screen readers treat it as a whole. `Event::Complete` arrives when the last slot fills.

```rust
use leno_rune_ui::{OtpInput, otp_input::{Event, Model}, theme};
use rune::{Cx, El, Env, Runtime};

#[derive(Default)]
struct Verify {
    code: Model,
    sent: Option<String>,
}

fn code(verify: &Verify, _: &mut Cx<Verify>) -> El {
    OtpInput::new("code", "Verification code")
        .split(3)
        .description("Enter the code from your email.")
        .build(theme(false), &verify.code, |s: &mut Verify| &mut s.code,
            |s, event, _| {
                if let Event::Complete(code) = event {
                    s.sent = Some(code);
                }
            })
}

let mut app = Runtime::new(Verify::default(), code, (320.0, 120.0), Env::default());
app.frame(0.0);
app.click("code");
app.frame(0.0);
app.paste("123 456");
app.frame(0.0);
assert_eq!(app.state.sent.as_deref(), Some("123456"));
```

Clear a rejected code with `Model::set("")` and pass the reason to `error`. For letters use `.kind(Kind::Alphanumeric)`, and `.masked(true)` for a code that others must not read.
