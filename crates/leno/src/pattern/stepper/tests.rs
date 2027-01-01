use super::{Mark, State, Status, Step, Stepper, state_text};

fn task(steps: [Step<&'static str>; 4], current: &'static str) -> Stepper<&'static str> {
    Stepper::new(steps, &current)
}

fn plain() -> [Step<&'static str>; 4] {
    ["a", "b", "c", "d"].map(Step::new)
}

fn states(stepper: &Stepper<&'static str>) -> Vec<State> {
    (0..4).filter_map(|at| stepper.state(at)).collect()
}

fn statuses(stepper: &Stepper<&'static str>) -> Vec<Status> {
    states(stepper).iter().map(|state| state.status).collect()
}

fn reach(stepper: &Stepper<&'static str>) -> Vec<bool> {
    states(stepper).into_iter().map(State::reachable).collect()
}

#[test]
fn steps_before_the_current_one_are_done() {
    use Status::{Current, Done, Upcoming};
    let stepper = task(plain(), "c");
    assert_eq!(statuses(&stepper), [Done, Done, Current, Upcoming]);
    let first = task(plain(), "missing");
    assert_eq!(first.current(), 0);
    assert_eq!(statuses(&first), [Current, Upcoming, Upcoming, Upcoming]);
}

#[test]
fn a_linear_task_reaches_back_and_one_step_forward() {
    let stepper = task(plain(), "b");
    assert_eq!(reach(&stepper), [true, true, true, false]);
    assert_eq!(stepper.press(3), None);
    assert_eq!(stepper.press(2), Some(&"c"));
    assert_eq!(stepper.press(0), Some(&"a"));
    assert_eq!(stepper.press(1), None, "already there");
    assert_eq!(stepper.press(9), None);
    assert_eq!(reach(&stepper.linear(false)), [true; 4]);
}

#[test]
fn done_and_disabled_steps_can_be_passed() {
    let [a, b, c, d] = plain();
    let stepper = task([a, b.mark(Mark::Done), c, d], "a");
    assert_eq!(statuses(&stepper)[1], Status::Done);
    assert_eq!(reach(&stepper), [true, true, true, false]);

    let [a, b, c, d] = plain();
    let stepper = task([a, b.disabled(true), c, d], "a");
    assert_eq!(reach(&stepper), [true, false, true, false]);
    assert_eq!(stepper.next(), Some(&"c"));
    assert_eq!(stepper.press(1), None);
}

#[test]
fn a_failed_step_stays_failed_and_blocks_what_follows() {
    let [a, b, c, d] = plain();
    let steps = [a, b.mark(Mark::Failed), c, d];
    let behind = task(steps.clone(), "c");
    assert_eq!(statuses(&behind)[1], Status::Failed);
    let ahead = task(steps.clone(), "a");
    assert_eq!(reach(&ahead), [true, true, false, false]);
    let here = task(steps, "b");
    let state = here.state(1);
    assert_eq!(
        state,
        Some(State {
            status: Status::Failed,
            current: true,
            disabled: false,
            locked: false,
        })
    );
}

#[test]
fn next_and_previous_skip_disabled_steps_and_stop_at_the_ends() {
    let [a, b, c, d] = plain();
    let steps = [a.disabled(true), b, c.disabled(true), d];
    let stepper = task(steps.clone(), "b");
    assert_eq!((stepper.previous(), stepper.next()), (None, Some(&"d")));
    let stepper = task(steps, "d");
    assert_eq!((stepper.previous(), stepper.next()), (Some(&"b"), None));
    let empty = Stepper::new([], &"a");
    assert_eq!((empty.state(0), empty.next()), (None, None));
}

#[test]
fn every_state_has_words() {
    let [a, b, c, d] = plain();
    let steps = [a.disabled(true), b.mark(Mark::Failed), c, d];
    let words = |stepper: &Stepper<_>| {
        states(stepper)
            .into_iter()
            .map(state_text)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        words(&task(steps.clone(), "b")),
        [
            "Done, disabled",
            "Current step, failed",
            "Not started",
            "Not available yet"
        ]
    );
    assert_eq!(
        words(&task(steps, "d")),
        ["Done, disabled", "Failed", "Done", "Current step"]
    );
}
