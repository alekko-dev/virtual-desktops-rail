use std::time::Duration;

const DELAY: Duration = Duration::from_millis(500);
const JUST_BEFORE_DELAY: Duration = Duration::from_millis(499);

#[derive(Clone, Copy)]
#[expect(
    dead_code,
    reason = "input contract for the pending picker tooltip policy"
)]
struct HoveredName<'a> {
    desktop_id: &'a str,
    full_name: &'a str,
    name_width: u32,
    available_width: u32,
}

const CLIPPED: HoveredName<'static> = HoveredName {
    desktop_id: "a",
    full_name: "Design & research — 日本語 🗂️",
    name_width: 241,
    available_width: 240,
};
const OTHER_CLIPPED: HoveredName<'static> = HoveredName {
    desktop_id: "b",
    full_name: "A different long desktop name",
    ..CLIPPED
};

// The picker currently has no tooltip. Replace this test-only adapter with the
// picker policy when it is implemented, then enable these cases in the default suite.
struct HoverTooltip;

impl HoverTooltip {
    fn new(_delay: Duration) -> Self {
        Self
    }

    fn update<'a>(
        &mut self,
        _now: Duration,
        _hovered_name: Option<HoveredName<'a>>,
    ) -> Option<&'a str> {
        None
    }
}

#[test]
#[ignore = "pending desktop picker tooltip policy"]
fn clipped_name_appears_in_full_only_after_continuous_hover() {
    let mut tooltip = HoverTooltip::new(DELAY);

    assert_eq!(tooltip.update(Duration::ZERO, Some(CLIPPED)), None);
    assert_eq!(tooltip.update(JUST_BEFORE_DELAY, Some(CLIPPED)), None);
    assert_eq!(
        tooltip.update(DELAY, Some(CLIPPED)),
        Some(CLIPPED.full_name)
    );
}

#[test]
#[ignore = "pending desktop picker tooltip policy"]
fn fitted_and_exact_fit_names_stay_hidden() {
    for name_width in [239, 240] {
        let mut tooltip = HoverTooltip::new(DELAY);
        let fitted = HoveredName {
            name_width,
            ..CLIPPED
        };

        assert_eq!(tooltip.update(Duration::ZERO, Some(fitted)), None);
        assert_eq!(tooltip.update(DELAY, Some(fitted)), None);

        // A wider rendering of the same name is eligible once it is cropped.
        assert_eq!(tooltip.update(DELAY, Some(CLIPPED)), None);
        assert_eq!(
            tooltip.update(DELAY * 2, Some(CLIPPED)),
            Some(CLIPPED.full_name)
        );
    }
}

#[test]
#[ignore = "pending desktop picker tooltip policy"]
fn moving_through_a_clipped_name_restarts_the_delay_on_the_next_desktop() {
    let mut tooltip = HoverTooltip::new(DELAY);

    assert_eq!(tooltip.update(Duration::ZERO, Some(CLIPPED)), None);
    assert_eq!(tooltip.update(JUST_BEFORE_DELAY, Some(OTHER_CLIPPED)), None);
    assert_eq!(tooltip.update(DELAY, Some(OTHER_CLIPPED)), None);
    assert_eq!(
        tooltip.update(JUST_BEFORE_DELAY + DELAY, Some(OTHER_CLIPPED)),
        Some(OTHER_CLIPPED.full_name)
    );
}

#[test]
#[ignore = "pending desktop picker tooltip policy"]
fn leaving_before_the_delay_cancels_the_pending_tip_even_on_reentry() {
    let mut tooltip = HoverTooltip::new(DELAY);

    assert_eq!(tooltip.update(Duration::ZERO, Some(CLIPPED)), None);
    assert_eq!(tooltip.update(JUST_BEFORE_DELAY, None), None);
    assert_eq!(tooltip.update(DELAY, Some(CLIPPED)), None);
    assert_eq!(
        tooltip.update(DELAY + JUST_BEFORE_DELAY, Some(CLIPPED)),
        None
    );
    assert_eq!(
        tooltip.update(DELAY * 2, Some(CLIPPED)),
        Some(CLIPPED.full_name)
    );
}

#[test]
#[ignore = "pending desktop picker tooltip policy"]
fn visible_tip_hides_immediately_when_hover_changes_or_ends() {
    let mut tooltip = HoverTooltip::new(DELAY);

    assert_eq!(tooltip.update(Duration::ZERO, Some(CLIPPED)), None);
    assert_eq!(
        tooltip.update(DELAY, Some(CLIPPED)),
        Some(CLIPPED.full_name)
    );
    assert_eq!(tooltip.update(DELAY, Some(OTHER_CLIPPED)), None);
    assert_eq!(
        tooltip.update(DELAY * 2, Some(OTHER_CLIPPED)),
        Some(OTHER_CLIPPED.full_name)
    );
    assert_eq!(tooltip.update(DELAY * 2, None), None);
    assert_eq!(tooltip.update(DELAY * 3, None), None);
}
