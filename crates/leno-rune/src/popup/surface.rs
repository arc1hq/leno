use leno::Reason;
use leno::behavior::hover::Part;
use leno::behavior::popup_controller::{FocusLocation, Interaction, Preset};
use rune::{El, Transition, Tx, col, el};

use super::Popup;
use crate::overlay;

impl Popup {
    pub fn surface<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        self.surface_with_transition(element, bind, None)
    }

    /// Apply a view's default transition unless the controller specifies its own.
    pub fn surface_with_transition<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
        fallback: Option<Transition>,
    ) -> El {
        let Some(transition) = self.transition.or(fallback) else {
            return overlay::surface(&self.id, self.panel(element, None, bind));
        };
        overlay::moving(
            &self.id,
            self.panel(element, Some(transition), bind),
            transition,
        )
    }

    fn escapable<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + 'static,
    ) -> El {
        element.key(&self.id).on_escape(move |s: &mut S, tx| {
            bind(s).interact(Interaction::Escape, tx);
        })
    }

    /// The dialog itself, for a layer that places it.
    pub(crate) fn modal<S: 'static>(
        &self,
        element: El,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let alert = self.preset == Preset::AlertDialog;
        self.escapable(element, bind.clone())
            .role(if alert { "alertdialog" } else { "dialog" })
            .focus_return(&self.trigger)
            .modal_tx(!alert, move |s: &mut S, tx| {
                bind(s).close(Reason::OutsidePress, tx);
            })
    }

    /// [`Self::modal`] for a panel that is modal only at times.
    pub(crate) fn sheet<S: 'static>(
        &self,
        element: El,
        modal: bool,
        escape: impl Fn(&mut S, &mut Tx) + 'static,
        outside: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let alert = self.preset == Preset::AlertDialog;
        let element = element
            .key(&self.id)
            .on_escape(escape)
            .role(if alert { "alertdialog" } else { "dialog" })
            .focus_return(&self.trigger);
        if modal {
            element.modal_tx(!alert, outside)
        } else {
            element
        }
    }

    /// A column that covers the window behind a dialog that moves by `transition`.
    pub(crate) fn layer(&self, transition: Option<Transition>) -> El {
        let layer =
            col()
                .key(format!("{}-layer", self.id))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        match transition {
            Some(transition) => layer.transition(overlay::around(transition)),
            None => layer,
        }
    }

    fn panel<S: 'static>(
        &self,
        element: El,
        transition: Option<Transition>,
        bind: impl Fn(&mut S) -> &mut Self + Clone + 'static,
    ) -> El {
        let element = match transition {
            Some(transition) => element.instant_changes().transition(transition),
            None => element,
        };
        if self.preset.dialog() {
            let modal = self.modal(element, bind);
            let layer = self.layer(transition);
            return match self.top {
                Some(share) => layer
                    .items_center()
                    .child(el().h_frac(share).a11y_hidden())
                    .child(modal),
                None => layer.center().child(modal),
            };
        }
        let element = self.escapable(element, bind.clone());
        let anchor = self.anchor.as_ref().unwrap_or(&self.trigger);
        let beside = [self.trigger.clone(), anchor.clone()];
        // A touch hovers nothing, so it has to land in one of these.
        let places = beside.each_ref().map(|key| rune::memo::window_layout(key));
        let element = element
            .anchored_fit(anchor, self.side, self.align, self.gap)
            .on_any_press({
                let outside = bind.clone();
                let id = self.id.clone();
                move |s: &mut S, _, p, tx| {
                    // A list opened inside is drawn elsewhere and still belongs here.
                    let listed = tx.focus_within(&id) && overlay::on_list(p, tx);
                    let beside = if p.touch() {
                        places.iter().flatten().any(|[x, y, w, h]| {
                            (*x..=x + w).contains(&p.window_x) && (*y..=y + h).contains(&p.window_y)
                        })
                    } else {
                        beside.iter().any(|key| tx.is_hovered(key))
                    };
                    if !overlay::inside(p) && !listed && !tx.is_hovered(&id) && !beside {
                        outside(s).close(Reason::OutsidePress, tx);
                    }
                }
            });
        let focus = bind.clone();
        let element = element
            .focus_return(&self.trigger)
            .chain_on_focus_within_change(move |s: &mut S, inside, tx| {
                let popup = focus(s);
                let location = if inside {
                    FocusLocation::Content
                } else if tx.focus_within(&popup.trigger) {
                    FocusLocation::Trigger
                } else {
                    FocusLocation::Outside
                };
                popup.interact(Interaction::Focus(location), tx);
            });
        let element = if self.hover {
            element.chain_on_hover_change_handler(rune::BoolHandler::new(
                move |s: &mut S, inside, tx| {
                    let event = if inside {
                        Interaction::EnterContent
                    } else {
                        Interaction::Leave(Part::Popup, [0.0; 2])
                    };
                    bind(s).interact(event, tx);
                },
            ))
        } else {
            element
        };
        element.role("dialog").focusable(true)
    }

    pub fn backdrop(&self, element: El) -> El {
        let (id, backdrop) = self.shade(element);
        overlay::surface(&id, backdrop)
    }

    /// [`Self::backdrop`] with a transition for the scrim and what holds it.
    pub fn backdrop_with_transition(&self, element: El, transition: Transition) -> El {
        let (id, backdrop) = self.shade(element);
        overlay::moving(&id, backdrop.transition(transition), transition)
    }

    fn shade(&self, element: El) -> (String, El) {
        let id = format!("{}-backdrop", self.id);
        let backdrop = element
            .key(&id)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .a11y_hidden();
        (id, backdrop)
    }

    pub fn title(&self, element: El) -> El {
        element.key(format!("{}-title", self.id)).role("heading")
    }

    pub fn description(&self, element: El) -> El {
        element.key(format!("{}-description", self.id))
    }

    pub fn labelled(&self, element: El) -> El {
        element.labelled_by(format!("{}-title", self.id))
    }

    pub fn described(&self, element: El) -> El {
        element.described_by(format!("{}-description", self.id))
    }
}
