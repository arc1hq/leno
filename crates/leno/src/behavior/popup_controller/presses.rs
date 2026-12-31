// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::Point;
use crate::behavior::layer::Layer;

use super::{FocusLocation, LayerPolicy, Opener, Outside, PopupController, Preset, Source};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surface<K> {
    pub layer: Layer<K>,
    pub policy: LayerPolicy,
    pub exiting: bool,
    pub shields_backdrop: bool,
    pub hover_owned: bool,
}

impl<T: Clone + PartialEq, P: Clone + PartialEq, R: Clone> PopupController<T, P, R> {
    pub fn surface<K>(&self, key: K, parent: Option<K>) -> Option<Surface<K>> {
        if !self.showing() && !self.exiting() {
            return None;
        }
        let policy = self.policy();
        let mut layer = policy.layer(key);
        layer.parent = parent;
        Some(Surface {
            layer,
            policy,
            exiting: self.exiting(),
            shields_backdrop: self.shields_backdrop(),
            hover_owned: self.opener() == Opener::Hover
                && self.intent.focus != FocusLocation::Content,
        })
    }
}

impl<K: PartialEq> Surface<K> {
    pub fn escape_target(stack: &[Self], mut takes_escape: impl FnMut(&K) -> bool) -> Option<&K> {
        stack
            .iter()
            .rev()
            .find(|surface| !surface.exiting && takes_escape(&surface.layer.key))
            .map(|surface| &surface.layer.key)
    }

    pub fn back_target(stack: &[Self]) -> Option<&K> {
        stack
            .iter()
            .rev()
            .find(|surface| !surface.exiting && surface.policy.takes_back())
            .map(|surface| &surface.layer.key)
    }

    fn within<'a>(stack: &'a [Self], mut target: Option<&'a K>, owner: &K) -> bool {
        for _ in 0..=stack.len() {
            let Some(key) = target else {
                return false;
            };
            if key == owner {
                return true;
            }
            target = stack
                .iter()
                .find(|surface| !surface.exiting && &surface.layer.key == key)
                .and_then(|surface| surface.layer.parent.as_ref());
        }
        false
    }

    pub fn displaced_by_hover<'a>(
        stack: &'a [Self],
        opening: &K,
        parent: Option<&K>,
    ) -> Vec<&'a K> {
        stack
            .iter()
            .filter(|surface| {
                !surface.exiting
                    && surface.hover_owned
                    && surface.policy.preset != Preset::Tooltip
                    && &surface.layer.key != opening
                    && !Self::within(stack, parent, &surface.layer.key)
            })
            .map(|surface| &surface.layer.key)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit<K> {
    Content(K),
    Trigger(K),
    Backdrop(K),
    Outside,
    Persistent,
    Scrollbar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Press<K> {
    pub hit: Hit<K>,
    pub point: Point,
    pub source: Source,
    pub primary: bool,
    pub focusable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutsidePress {
    pub phase: Outside,
    pub source: Source,
    pub focusable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressPlan<K> {
    pub dismiss: Vec<(K, OutsidePress)>,
    pub consume: bool,
}

impl<K> Default for PressPlan<K> {
    fn default() -> Self {
        Self {
            dismiss: Vec::new(),
            consume: false,
        }
    }
}

impl<K: Clone + PartialEq> Press<K> {
    fn inside(&self, layers: &[Surface<K>], owner: &K) -> bool {
        let target = match &self.hit {
            Hit::Content(key) | Hit::Trigger(key) => Some(key),
            Hit::Backdrop(key) => layers
                .iter()
                .find(|s| &s.layer.key == key)
                .and_then(|s| s.layer.parent.as_ref()),
            Hit::Persistent | Hit::Scrollbar => return true,
            Hit::Outside => return false,
        };
        Surface::within(layers, target, owner)
    }

    fn plan(&self, layers: &[Surface<K>], phase: Outside) -> PressPlan<K> {
        let mut plan = PressPlan::default();
        for surface in layers.iter().rev() {
            let layer = &surface.layer;
            if self.inside(layers, &layer.key) {
                if layer.peek && matches!(&self.hit, Hit::Trigger(key) if key == &layer.key) {
                    continue;
                }
                break;
            }
            if surface.exiting {
                if !layer.modal {
                    continue;
                }
                plan.consume |= surface.shields_backdrop
                    && matches!(&self.hit, Hit::Backdrop(key) if key == &layer.key);
                break;
            }
            if surface.policy.shield() && plan.consume {
                break;
            }
            plan.consume |= layer.modal;
            plan.dismiss.push((
                layer.key.clone(),
                OutsidePress {
                    phase,
                    source: self.source,
                    focusable: self.focusable,
                },
            ));
            if surface.policy.shield() {
                break;
            }
        }
        plan
    }
}

#[derive(Clone, Debug)]
pub struct PressRouter<K> {
    pending: Option<(K, Press<K>)>,
    touch: Option<Press<K>>,
    swallow: bool,
}

impl<K> Default for PressRouter<K> {
    fn default() -> Self {
        Self {
            pending: None,
            touch: None,
            swallow: false,
        }
    }
}

impl<K: Clone + PartialEq> PressRouter<K> {
    pub fn down(&mut self, press: Press<K>, layers: &[Surface<K>]) -> PressPlan<K> {
        *self = Self::default();
        if press.source == Source::Touch {
            self.touch = Some(press);
            return PressPlan::default();
        }
        let mut plan = press.plan(layers, Outside::Down);
        if let Some((first, _)) = plan.dismiss.first()
            && layers
                .iter()
                .any(|s| s.layer.key == *first && s.policy.outside == Outside::Release)
        {
            if !press.primary {
                return PressPlan::default();
            }
            self.pending = Some((first.clone(), press));
            plan.dismiss.clear();
        }
        self.swallow = plan.consume;
        plan
    }

    pub fn up(&mut self, release: &Press<K>, layers: &[Surface<K>]) -> PressPlan<K> {
        if let Some((key, down)) = self.pending.take()
            && layers.iter().any(|s| !s.exiting && s.layer.key == key)
            && !release.inside(layers, &key)
        {
            return down.plan(layers, Outside::Release);
        }
        PressPlan::default()
    }

    pub fn click(
        &mut self,
        point: Point,
        pointer_click: bool,
        layers: &[Surface<K>],
    ) -> PressPlan<K> {
        if std::mem::take(&mut self.swallow) && pointer_click {
            return PressPlan {
                consume: true,
                ..PressPlan::default()
            };
        }
        if let Some(touch) = self.touch.take()
            && (touch.point[0] - point[0]).hypot(touch.point[1] - point[1]) <= 10.0
        {
            return touch.plan(layers, Outside::Release);
        }
        PressPlan::default()
    }
}
