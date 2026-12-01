//! The rules engine: XP, levels, goals, the streak, quests, achievements and the rewards they grant
//! (ADR-0013). Challenges join it later in stage 4, tips in stage 6.
//!
//! Everything here is pure: numbers in, numbers out. The projector calls `xp` while it writes a
//! session, and `rewards` runs on the projector thread after a pass, so none of it touches typing.

pub mod achievements;
pub mod calendar;
pub mod goals;
pub mod levels;
pub mod quests;
pub mod rewards;
pub mod store;
pub mod streak;
pub mod xp;
