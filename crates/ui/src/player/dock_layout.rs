//! Geometry of the two floating dock columns, independent of GTK and audio.
pub(super) const GAP: i32 = 8;
// Conservative allowance for the popover border, padding and theme.
pub(super) const FRAME: i32 = 24;
pub(super) const AUX_WIDTH: i32 = 400;
const AUX_PREFERRED: i32 = 480;
pub(super) const AUX_MINIMUM: i32 = 180;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Column {
    /// Total height budgets, including the popover's frame; zero means closed.
    pub instrument: i32,
    pub auxiliary: i32,
}

impl Column {
    pub fn offset(self) -> i32 {
        if self.instrument == 0 { 0 } else { self.instrument + GAP }
    }
}

/// Keep the instrument closest to the dock, then the auxiliary above it.
/// Reduce the instrument to its usable minimum. If both cannot fit,
/// suspend the instrument projection while keeping the auxiliary open.
pub(super) fn column(room: i32, instrument: bool, auxiliary: bool, _right: bool) -> Column {
    allocate_column(room, instrument.then_some((284, 220)), auxiliary)
}

/// Budget of the complementary detail, including its frame and a compact
/// projection only when it must float. Below this budget retain the request
/// without putting inaccessible sliders behind a scrollbar.
pub(super) fn detail_budget(room: i32, floating_compact: bool, requested: bool, _right: bool) -> bool {
    requested && room >= 220 + if floating_compact { 104 } else { 0 }
}

/// When width is scarce the same compact controls float below the detail.
/// The short-window fallback still exposes those controls and the arrows.
pub(super) fn projection_column(
    room: i32, floating_compact: bool, detail: bool, auxiliary: bool, right: bool,
) -> Column {
    let detail = detail_budget(room, floating_compact, detail, right);
    let sizes = match (floating_compact, detail) {
        (true, true) => Some((388, 324)),
        (true, false) => Some((128, 104)),
        (false, true) => return column(room, true, auxiliary, right),
        (false, false) => return column(room, false, auxiliary, right),
    };
    allocate_column(room, sizes, auxiliary)
}

fn allocate_column(room: i32, sizes: Option<(i32, i32)>, auxiliary: bool) -> Column {
    let room = room.max(0);
    let Some((preferred, minimum)) = sizes else {
        return Column { instrument: 0, auxiliary: if auxiliary { room.min(AUX_PREFERRED) } else { 0 } };
    };
    if !auxiliary {
        return Column { instrument: room.min(preferred), auxiliary: 0 };
    }
    if room < minimum + GAP + AUX_MINIMUM {
        return Column { instrument: 0, auxiliary: room.min(AUX_PREFERRED) };
    }
    let instrument = preferred.min(room - GAP - AUX_MINIMUM);
    Column {
        instrument,
        auxiliary: (room - instrument - GAP).min(AUX_PREFERRED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_dock_quad_columns_fit_and_keep_a_gap() {
        for room in 0..=2160 {
            for right in [false, true] {
                for instrument in [false, true] {
                    for auxiliary in [false, true] {
                        let p = column(room, instrument, auxiliary, right);
                        assert!(p.instrument >= 0 && p.auxiliary >= 0);
                        assert!(p.instrument <= room && p.auxiliary <= room);
                        if !instrument { assert_eq!(p.instrument, 0); }
                        if !auxiliary { assert_eq!(p.auxiliary, 0); } else if room > 0 { assert!(p.auxiliary > 0); }
                        if p.instrument > 0 && p.auxiliary > 0 {
                            assert!(p.auxiliary >= AUX_MINIMUM);
                            assert_eq!(p.offset(), p.instrument + GAP);
                            assert!(p.offset() + p.auxiliary <= room);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn freequency_dock_dual_level_budget_keeps_compact_in_short_windows() {
        for room in 0..=2160 {
            for floating in [false, true] {
                for requested in [false, true] {
                    for auxiliary in [false, true] {
                        let p = projection_column(room, floating, requested, auxiliary, true);
                        assert!(p.instrument + p.auxiliary <= room);
                        assert_eq!(p, projection_column(room, floating, requested, auxiliary, false));
                        if !floating && !detail_budget(room, false, requested, true) {
                            assert_eq!(p.instrument, 0);
                        }
                        if floating && detail_budget(room, true, requested, true) && (!auxiliary || p.instrument > 0) {
                            assert!(p.instrument >= 324);
                        }
                    }
                }
            }
        }
        assert_eq!(projection_column(900, true, true, false, true).instrument, 388);
        assert_eq!(projection_column(200, true, true, false, true).instrument, 128);
        assert_eq!(projection_column(200, false, true, false, true).instrument, 0);
    }

    #[test]
    fn freequency_dock_quad_full_and_short_desktops() {
        let left = column(900, true, true, false);
        let right = column(900, true, true, true);
        assert_eq!(left, Column { instrument: 284, auxiliary: 480 });
        assert_eq!(right, Column { instrument: 284, auxiliary: 480 });
        assert_eq!(column(360, true, true, true).auxiliary, 360);
        assert_eq!(column(360, false, true, true).auxiliary, 360);
        assert_eq!(column(400, true, true, true), Column { instrument: 0, auxiliary: 400 });
        assert_eq!(column(0, true, true, true), Column::default());
    }
}
