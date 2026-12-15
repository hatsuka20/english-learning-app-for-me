use fsrs::{FSRS, MemoryState};
use serde::{Deserialize, Serialize};

use crate::Result;

/// Hard (2) is intentionally not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rating {
    Again = 1,
    Good = 3,
    Easy = 4,
}

/// Our own copy of `fsrs::MemoryState`, so that the crate's type stays out of the rest of the code.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SrsState {
    pub stability: f32,
    pub difficulty: f32,
    pub stability_fast: f32,
}

impl From<SrsState> for MemoryState {
    fn from(state: SrsState) -> Self {
        Self {
            stability: state.stability,
            difficulty: state.difficulty,
            stability_fast: state.stability_fast,
        }
    }
}

impl From<MemoryState> for SrsState {
    fn from(state: MemoryState) -> Self {
        Self {
            stability: state.stability,
            difficulty: state.difficulty,
            stability_fast: state.stability_fast,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SchedulerConfig {
    pub desired_retention: f32,
    pub max_interval_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SrsUpdate {
    pub state: SrsState,
    pub interval_days: u32,
}

/// Computes the next memory state and interval. `prev` is `None` for a card never answered.
pub fn schedule(
    prev: Option<SrsState>,
    rating: Rating,
    elapsed_days: u32,
    cfg: &SchedulerConfig,
) -> Result<SrsUpdate> {
    let next =
        FSRS::new(&[])?.next_states(prev.map(Into::into), cfg.desired_retention, elapsed_days)?;
    let chosen = match rating {
        Rating::Again => next.again,
        Rating::Good => next.good,
        Rating::Easy => next.easy,
    };
    Ok(SrsUpdate {
        state: chosen.memory.into(),
        // A float-to-int cast saturates, so an extreme interval still ends up at the maximum.
        interval_days: (chosen.interval.round() as u32).clamp(1, cfg.max_interval_days),
    })
}
