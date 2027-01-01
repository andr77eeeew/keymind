//! The rules engine: XP, levels, goals, the streak, quests, achievements and the rewards they grant
//! (ADR-0013), the results of challenges and ghost races (ADR-0014), and the
//! weekly events (ADR-0020), when a reminder comes (ADR-0024),
//! and the tips (ADR-0025). `experiments` only reads the list of experiments for the Brain screen.
//!
//! Everything here is pure: numbers in, numbers out. The projector calls `xp` while it writes a
//! session, and `rewards` runs on the projector thread after a pass, so none of it touches typing.

pub mod achievements;
pub mod calendar;
pub mod challenges;
pub mod events;
pub mod experiments;
pub mod goals;
pub mod levels;
pub mod quests;
pub mod reminders;
pub mod rewards;
pub mod store;
pub mod streak;
pub mod tips;
pub mod xp;
