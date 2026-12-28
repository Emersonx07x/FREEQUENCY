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
/// Reduce the instrument to its usable minimum before sacrificing the
/// auxiliary. If both cannot be used, leave the instrument alone; callers
/// opening a new auxiliary may instead explicitly close the instrument.
pub(super) fn column(room: i32, instrument: bool, auxiliary: bool, right: bool) -> Column {
    let room = room.max(0);
    let (preferred, minimum) = if right { (260 + FRAME, 160 + FRAME) }
        else { (150 + FRAME, 100 + FRAME) };
    if !instrument {
        return Column { instrument: 0, auxiliary: if auxiliary { room.min(AUX_PREFERRED) } else { 0 } };
    }
    if !auxiliary || room < minimum + GAP + AUX_MINIMUM {
        return Column { instrument: room.min(preferred), auxiliary: 0 };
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
                        if !auxiliary { assert_eq!(p.auxiliary, 0); }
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
    fn freequency_dock_quad_full_and_short_desktops() {
        let left = column(900, true, true, false);
        let right = column(900, true, true, true);
        assert_eq!(left, Column { instrument: 174, auxiliary: 480 });
        assert_eq!(right, Column { instrument: 284, auxiliary: 480 });
        assert_eq!(column(360, true, true, true).auxiliary, 0);
        assert_eq!(column(360, false, true, true).auxiliary, 360);
        assert_eq!(column(400, true, true, true), Column { instrument: 212, auxiliary: 180 });
        assert_eq!(column(0, true, true, true), Column::default());
    }
}
