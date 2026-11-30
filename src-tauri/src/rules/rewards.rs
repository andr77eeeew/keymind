//! Which rewards are due (ADR-0013). XP is derived and never written, but a level once reached is
//! written as `reward_granted`, so it stays after a change of the rules and is shown once.

use std::collections::HashSet;

use super::levels::level_of;
use crate::journal::event::{RewardGranted, RewardKind};

const LEVEL_PREFIX: &str = "level-";

pub fn level_id(level: u32) -> String {
    format!("{LEVEL_PREFIX}{level}")
}

/// The level of a `level-N` id.
pub fn level_of_id(id: &str) -> Option<u32> {
    id.strip_prefix(LEVEL_PREFIX)?.parse().ok()
}

/// What the derived tables say: all XP earned, and the highest level the journal has granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Standing {
    pub total_xp: u64,
    pub granted_level: u32,
}

/// The rewards this run has written. The projector reads them back only on its next pass, and
/// until then they must not be written again.
#[derive(Debug, Default)]
pub struct Ledger {
    written: HashSet<String>,
}

impl Ledger {
    /// The rewards due at `ts`. Only the level reached is granted, not each one passed on the way,
    /// so a history typed before this version gives one reward, not ten.
    pub fn due(&self, standing: Standing, ts: &str) -> Vec<RewardGranted> {
        let reached = level_of(standing.total_xp, 0).level;
        let written = self
            .written
            .iter()
            .filter_map(|id| level_of_id(id))
            .max()
            .unwrap_or(0);
        if reached < 2 || reached <= standing.granted_level.max(written) {
            return Vec::new();
        }
        vec![RewardGranted {
            ts: ts.to_owned(),
            id: level_id(reached),
            kind: RewardKind::Level,
            xp: None,
        }]
    }

    /// Leaves out what this run has already written, while the projector has not read it back.
    pub fn unwritten<T>(&self, due: Vec<T>, id: impl Fn(&T) -> &str) -> Vec<T> {
        due.into_iter()
            .filter(|item| !self.written.contains(id(item)))
            .collect()
    }

    /// Call once the rewards are in the journal.
    pub fn record(&mut self, rewards: &[RewardGranted]) {
        self.written
            .extend(rewards.iter().map(|reward| reward.id.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::levels::threshold;

    const TS: &str = "2026-11-30T10:00:00Z";

    fn standing(total_xp: u64, granted_level: u32) -> Standing {
        Standing {
            total_xp,
            granted_level,
        }
    }

    #[test]
    fn ids_read_back() {
        assert_eq!(level_id(12), "level-12");
        assert_eq!(level_of_id("level-12"), Some(12));
        assert_eq!(level_of_id("first-session"), None);
        assert_eq!(level_of_id("level-x"), None);
    }

    #[test]
    fn level_one_is_where_everyone_starts() {
        assert!(Ledger::default().due(standing(499, 0), TS).is_empty());
    }

    #[test]
    fn a_new_level_is_granted_once() {
        let mut ledger = Ledger::default();
        let due = ledger.due(standing(500, 0), TS);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].id, "level-2");
        assert_eq!(due[0].kind, RewardKind::Level);
        assert_eq!(due[0].ts, TS);

        // Written, but not yet read back by the projector.
        ledger.record(&due);
        assert!(ledger.due(standing(600, 0), TS).is_empty());
        // Read back.
        assert!(Ledger::default().due(standing(600, 2), TS).is_empty());
    }

    #[test]
    fn a_long_history_gives_only_the_level_reached() {
        let due = Ledger::default().due(standing(threshold(10) + 5, 0), TS);
        let ids: Vec<_> = due.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["level-10"]);
    }

    #[test]
    fn a_level_granted_above_the_xp_is_not_granted_again() {
        assert!(
            Ledger::default()
                .due(standing(threshold(4), 6), TS)
                .is_empty()
        );
        assert_eq!(
            Ledger::default().due(standing(threshold(7), 6), TS)[0].id,
            "level-7"
        );
    }
}
