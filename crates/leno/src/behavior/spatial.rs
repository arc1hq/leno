// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/spatial.md")]

use crate::Rect;

pub use super::roving::Arrow as Direction;

pub fn nearest_in_direction(
    origin: Rect,
    candidates: &[Rect],
    direction: Direction,
) -> Option<usize> {
    nearest(
        origin,
        candidates,
        match direction {
            Direction::Up => [0.0, -1.0],
            Direction::Down => [0.0, 1.0],
            Direction::Left => [-1.0, 0.0],
            Direction::Right => [1.0, 0.0],
        },
    )
}

pub fn nearest([x, y, w, h]: Rect, candidates: &[Rect], [dx, dy]: crate::Point) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .filter_map(|(index, &[left, top, width, height])| {
            let horizontal = left - x + (width - w) * 0.5;
            let vertical = top - y + (height - h) * 0.5;
            let ahead = dx * horizontal + dy * vertical;
            let aside = (dx * vertical - dy * horizontal).abs();
            let score = ahead + 2.0 * aside;
            (ahead > 0.0 && score.is_finite()).then_some((index, aside > ahead, score))
        })
        .min_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|entry| entry.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_aligned_targets_and_keeps_the_first_tie() {
        let origin = [0.0, 0.0, 10.0, 10.0];
        let candidates = [
            [2.0, 3.0, 10.0, 10.0],
            [100.0, 0.0, 10.0, 10.0],
            [100.0, 0.0, 10.0, 10.0],
        ];
        assert_eq!(
            nearest_in_direction(origin, &candidates, Direction::Right),
            Some(1)
        );
        assert_eq!(
            nearest_in_direction(origin, &candidates, Direction::Up),
            None
        );
    }
}
