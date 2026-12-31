//! The XP of one session (ADR-0013). XP pays for the quality of practice, not for time alone:
//! minutes of real typing, scaled by accuracy, plus a bonus when the focus key got faster.

/// Ten XP for each minute of practice, so one XP per six seconds.
const MS_PER_XP: f64 = 6_000.0;
/// Shorter sessions earn nothing, so a burst of starts and stops is not worth anything.
pub const MIN_PRACTICE_MS: f64 = 10_000.0;
/// Zen has no text to check against, so it earns half of what a perfect session would.
pub const ZEN_FACTOR: f64 = 0.5;
/// One XP for each millisecond the focus key gained, up to this.
pub const MAX_BONUS: u32 = 20;
/// Below this a mean time in one session says little, as on the summary.
pub const ENOUGH_SAMPLES: i64 = 5;
/// The most an event may multiply. More only comes from a mistake in a file or a damaged line.
pub const MAX_XP_FACTOR: u32 = 5;

/// What a session gives the XP rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XpInput {
    pub zen: bool,
    /// Milliseconds of typing, each gap between presses counted up to the gap limit.
    pub practice_ms: f64,
    /// Percent. `None` when nothing was judged.
    pub accuracy: Option<f64>,
    /// How many milliseconds the focus key gained, in an adaptive session that measured it.
    pub focus_gain_ms: Option<i64>,
}

/// The XP of a session, in the parts the summary shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Xp {
    /// XP for the minutes of practice, before accuracy.
    pub base: u32,
    /// XP for the gain on the focus key.
    pub bonus: u32,
    /// Extra XP of a weekly event.
    pub event: u32,
    pub total: u32,
}

impl Xp {
    /// The XP of a session that a weekly event counts `factor` times (ADR-0020). The whole of it
    /// counts, bonus included, and the extra part is kept apart for the summary.
    pub fn times(self, factor: u32) -> Self {
        let event = self.total * (factor.clamp(1, MAX_XP_FACTOR) - 1);
        Self {
            event,
            total: self.total + event,
            ..self
        }
    }
}

pub fn session_xp(input: &XpInput) -> Xp {
    if input.practice_ms.is_nan() || input.practice_ms < MIN_PRACTICE_MS {
        return Xp::default();
    }
    let base = (input.practice_ms / MS_PER_XP).floor();
    let factor = if input.zen {
        ZEN_FACTOR
    } else {
        input.accuracy.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0
    };
    let quality = (base * factor).round();
    let bonus = input
        .focus_gain_ms
        .map_or(0, |gain| gain.clamp(0, i64::from(MAX_BONUS)));
    // Practice time is bounded by the journal, so these fit easily.
    let base = base as u32;
    let bonus = u32::try_from(bonus).unwrap_or(0);
    Xp {
        base,
        bonus,
        event: 0,
        total: quality as u32 + bonus,
    }
}

/// The gain on the focus key in whole milliseconds, rounded on each side as the summary rounds the
/// two columns. `None` without an estimate at the start or with too few samples in the session. For an
/// adaptive session the estimate is the one for practice text (ADR-0029).
pub fn focus_gain(expected_ms: Option<f64>, samples: i64, sum_us: i64) -> Option<i64> {
    let expected = expected_ms?;
    if samples < ENOUGH_SAMPLES {
        return None;
    }
    let after = sum_us as f64 / samples as f64 / 1000.0;
    Some(expected.round() as i64 - after.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(practice_ms: f64, accuracy: Option<f64>) -> XpInput {
        XpInput {
            zen: false,
            practice_ms,
            accuracy,
            focus_gain_ms: None,
        }
    }

    #[test]
    fn the_summary_mockup_adds_up() {
        // 3 minutes at 97% with a 12 ms gain: 30, × 0.97, +12.
        let xp = session_xp(&XpInput {
            focus_gain_ms: Some(12),
            ..input(180_000.0, Some(97.0))
        });
        assert_eq!(
            xp,
            Xp {
                base: 30,
                bonus: 12,
                event: 0,
                total: 41
            }
        );
    }

    #[test]
    fn an_event_counts_the_whole_session_again() {
        let xp = session_xp(&XpInput {
            focus_gain_ms: Some(12),
            ..input(180_000.0, Some(97.0))
        });
        let doubled = xp.times(2);
        assert_eq!((doubled.event, doubled.total), (41, 82));
        assert_eq!((doubled.base, doubled.bonus), (xp.base, xp.bonus));
        assert_eq!(xp.times(1), xp);
        // Only a damaged line has such factors.
        assert_eq!(xp.times(0), xp);
        assert_eq!(xp.times(u32::MAX).total, 41 * 5);
    }

    #[test]
    fn ten_seconds_is_the_least_that_counts() {
        assert_eq!(session_xp(&input(9_999.0, Some(100.0))), Xp::default());
        assert_eq!(session_xp(&input(10_000.0, Some(100.0))).total, 1);
        assert_eq!(session_xp(&input(f64::NAN, Some(100.0))), Xp::default());
    }

    #[test]
    fn a_short_session_gets_no_bonus_either() {
        let xp = session_xp(&XpInput {
            focus_gain_ms: Some(15),
            ..input(5_000.0, Some(100.0))
        });
        assert_eq!(xp.total, 0);
    }

    #[test]
    fn zen_earns_half() {
        let xp = session_xp(&XpInput {
            zen: true,
            ..input(60_000.0, None)
        });
        assert_eq!(xp.base, 10);
        assert_eq!(xp.total, 5);
    }

    #[test]
    fn nothing_judged_earns_nothing_outside_zen() {
        assert_eq!(session_xp(&input(60_000.0, None)).total, 0);
    }

    #[test]
    fn the_bonus_is_capped_and_never_negative() {
        let with = |gain| {
            session_xp(&XpInput {
                focus_gain_ms: Some(gain),
                ..input(60_000.0, Some(100.0))
            })
            .bonus
        };
        assert_eq!(with(35), MAX_BONUS);
        assert_eq!(with(-40), 0);
        assert_eq!(with(7), 7);
    }

    #[test]
    fn the_gain_rounds_each_side_and_needs_samples() {
        // Before 412.4 rounds to 412, after 388.6 to 389.
        assert_eq!(focus_gain(Some(412.4), 5, 5 * 388_600), Some(23));
        assert_eq!(focus_gain(Some(412.0), 4, 4 * 300_000), None);
        assert_eq!(focus_gain(None, 50, 50 * 300_000), None);
        assert_eq!(focus_gain(Some(300.0), 5, 5 * 320_000), Some(-20));
    }
}
