//! The rules engine: XP, levels and the rewards they grant (ADR-0013). Goals, quests and
//! achievements join it later in stage 4, tips in stage 6.
//!
//! Everything here is pure: numbers in, numbers out. The projector calls `xp` while it writes a
//! session, and `rewards` runs on the projector thread after a pass, so none of it touches typing.

pub mod levels;
pub mod rewards;
pub mod xp;
