use super::{Direction, Shown};

/// Distances for a stack that grows up from its bottom edge. Collapsed toasts
/// scale about their bottom center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    pub width: f32,
    /// Space between toasts while the stack is expanded.
    pub gap: f32,
    /// How far each collapsed toast shows above the one in front.
    pub peek: f32,
    /// Scale lost per toast behind the front.
    pub shrink: f32,
    /// How far a leaving toast travels, as a multiple of its own size.
    pub travel: f32,
}

/// Where one toast rests. `x` and `y` move its bottom center from the stack's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    /// Height before scaling. Collapsed toasts share the front one's.
    pub height: f32,
    pub opacity: f32,
    /// Whether the toast is behind the front of a collapsed stack, where only its edge shows.
    pub behind: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// One pose per toast, in the order given.
    pub poses: Vec<Pose>,
    /// Height the pointer must stay within to keep the stack expanded.
    pub extent: f32,
}

impl Stack {
    /// Place `shown` toasts. `height` measures a toast's own content.
    pub fn layout<D>(
        self,
        shown: &[Shown<'_, D>],
        expanded: bool,
        height: impl Fn(&str) -> f32,
    ) -> Layout {
        let heights: Vec<f32> = shown.iter().map(|s| height(s.id)).collect();
        let open: Vec<f32> = shown
            .iter()
            .zip(&heights)
            .filter(|(s, _)| !s.closing && !s.limited)
            .map(|(_, h)| *h)
            .collect();
        let front = open.first().copied();
        let mut above = 0.0;
        let poses = shown
            .iter()
            .zip(&heights)
            .map(|(s, &own)| {
                let pose = self.pose(s, expanded, own, front.unwrap_or(own), above);
                if !s.closing {
                    above += own + self.gap;
                }
                pose
            })
            .collect();
        let behind = count(open.len().saturating_sub(1));
        let extent = if expanded {
            open.iter().sum::<f32>() + behind * self.gap
        } else {
            front.unwrap_or_default() + behind * self.peek
        };
        Layout { poses, extent }
    }

    fn pose<D>(self, s: &Shown<'_, D>, expanded: bool, own: f32, front: f32, above: f32) -> Pose {
        let behind = !expanded && s.index > 0;
        let k = count(s.index);
        let mut pose = if behind {
            let scale = (1.0 - k * self.shrink).max(0.0);
            Pose {
                x: 0.0,
                y: -(k * self.peek + (1.0 - scale) * front),
                scale,
                height: front,
                opacity: 1.0,
                behind,
            }
        } else {
            Pose {
                x: 0.0,
                y: if expanded { -above } else { 0.0 },
                scale: 1.0,
                height: own,
                opacity: 1.0,
                behind,
            }
        };
        if s.limited || s.closing {
            pose.opacity = 0.0;
        }
        if s.closing {
            let (across, down) = (self.width * self.travel, pose.height * self.travel);
            match s.left_by {
                Some(Direction::Right) => pose.x += across,
                Some(Direction::Left) => pose.x -= across,
                Some(Direction::Up) => pose.y -= down,
                Some(Direction::Down) | None => pose.y += down,
            }
        }
        pose
    }
}

fn count(n: usize) -> f32 {
    u16::try_from(n).map_or(f32::from(u16::MAX), f32::from)
}

#[cfg(test)]
mod tests;
