//! Temporary same-desktop evidence for an ordinary window displaced by target loss.
use crate::{Action, Display, Layout, Window};

const STABLE_MS: u64 = 100;
const RETURN_WINDOW_MS: u64 = 3000;

#[derive(Clone, Debug)]
pub(crate) struct DisplayRecovery {
    origin: Layout,
    display: Display,
    fallback: Option<(Layout, u64)>,
    fallback_confirmed: bool,
    return_seen: Option<u64>,
    return_sample: Option<(Layout, u64)>,
}

pub(crate) enum Decision {
    Hold(&'static str),
    Release(&'static str),
    Recovered,
    Restore(Action),
}

impl DisplayRecovery {
    pub(crate) fn begin(
        window: &Window,
        previous: &[Display],
        active: &[Display],
    ) -> Result<Self, &'static str> {
        let frame = ordinary_frame(window).ok_or("origin_not_ordinary_and_visible")?;
        let display = previous
            .iter()
            .find(|display| display.contains_layout(&window.layout))
            .ok_or("origin_surface_not_in_previous_topology")?;
        if active
            .iter()
            .any(|current| current.target == display.target)
        {
            return Err("original_target_still_active");
        }
        if !contains(display.bounds, frame) {
            return Err("origin_frame_outside_target_bounds");
        }
        Ok(Self {
            origin: window.layout.clone(),
            display: display.clone(),
            fallback: None,
            fallback_confirmed: false,
            return_seen: None,
            return_sample: None,
        })
    }

    pub(crate) fn observe(&mut self, window: &Window, active: &[Display], tick: u64) -> Decision {
        let Some(frame) = ordinary_frame(window) else {
            return Decision::Release("window_no_longer_ordinary_and_visible");
        };
        let Some(surface) = active
            .iter()
            .find(|display| display.contains_layout(&window.layout))
        else {
            return Decision::Release("window_surface_not_in_active_topology");
        };
        let original_frame = self.origin.visible.unwrap();
        let returned = active
            .iter()
            .find(|display| display.target == self.display.target);
        let Some(display) = returned else {
            if self.return_seen.is_some() {
                return Decision::Release("target_lost_again");
            }
            // Windows can report the old frame before fitting it to the remaining panel.
            if contains(surface.work_area, original_frame) {
                return Decision::Release("original_frame_fits_fallback_work_area");
            }
            if !contains(surface.bounds, frame) {
                return if self.fallback.is_none() {
                    Decision::Hold("waiting_for_fit_on_fallback")
                } else {
                    Decision::Release("fitted_frame_left_fallback_surface")
                };
            }
            match &self.fallback {
                Some((layout, since)) if layout == &window.layout => {
                    self.fallback_confirmed |= tick.saturating_sub(*since) >= STABLE_MS;
                }
                Some(_) if self.fallback_confirmed => {
                    return Decision::Release("confirmed_fallback_layout_changed");
                }
                _ => self.fallback = Some((window.layout.clone(), tick)),
            }
            return Decision::Hold(if self.fallback_confirmed {
                "fallback_confirmed"
            } else {
                "waiting_for_stable_fallback"
            });
        };
        let first_return = *self.return_seen.get_or_insert(tick);
        if tick.saturating_sub(first_return) > RETURN_WINDOW_MS {
            return Decision::Release("return_deadline_elapsed");
        }
        if display.contains_layout(&window.layout)
            && display.dpi == self.display.dpi
            && frame == original_frame
            && window.layout.normal == self.origin.normal
        {
            return Decision::Recovered;
        }
        if !self.fallback_confirmed {
            return Decision::Release("fallback_was_not_confirmed");
        }
        if !self
            .fallback
            .as_ref()
            .is_some_and(|(layout, _)| layout.visible == Some(frame))
        {
            return Decision::Release("return_frame_differs_from_fallback");
        }
        if display.bounds != self.display.bounds
            || display.work_area != self.display.work_area
            || display.dpi != self.display.dpi
        {
            self.return_sample = None;
            return Decision::Hold("returned_display_context_differs");
        }
        if !self.return_sample.as_ref().is_some_and(|(layout, since)| {
            layout == &window.layout && tick.saturating_sub(*since) >= STABLE_MS
        }) {
            if self
                .return_sample
                .as_ref()
                .is_none_or(|(layout, _)| layout != &window.layout)
            {
                self.return_sample = Some((window.layout.clone(), tick));
            }
            return Decision::Hold("waiting_for_stable_return");
        }
        let mut layout = self.origin.clone();
        layout.monitor.clone_from(&display.monitor);
        Decision::Restore(Action::RestoreDisplay {
            display: display.clone(),
            layout,
        })
    }

    pub(crate) fn evidence(&self) -> crate::model::RecoveryEvidence<'_> {
        crate::model::RecoveryEvidence {
            original: &self.origin,
            display: &self.display,
            fallback: self.fallback.as_ref().map(|(layout, _)| layout),
            fallback_since: self.fallback.as_ref().map(|(_, since)| *since),
            fallback_confirmed: self.fallback_confirmed,
            return_seen: self.return_seen,
            return_since: self.return_sample.as_ref().map(|(_, since)| *since),
            return_deadline: self
                .return_seen
                .map(|tick| tick.saturating_add(RETURN_WINDOW_MS)),
        }
    }
}

fn ordinary_frame(window: &Window) -> Option<[i32; 4]> {
    (!window.minimized
        && window.popup.is_none()
        && !window.layout.maximized
        && window.layout.arranged == Some(false))
    .then_some(window.layout.visible)
    .flatten()
}

fn contains([left, top, right, bottom]: [i32; 4], frame: [i32; 4]) -> bool {
    frame[0] >= left
        && frame[1] >= top
        && frame[2] <= right
        && frame[3] <= bottom
        && frame[0] < frame[2]
        && frame[1] < frame[3]
}
