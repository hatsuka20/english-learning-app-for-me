use chrono::{DateTime, FixedOffset, TimeDelta};

use crate::settings::Settings;

#[derive(Debug, Clone, Copy)]
pub struct PopupContext {
    pub now: DateTime<FixedOffset>,
    pub card_available: bool,
    pub last_closed_at: Option<DateTime<FixedOffset>>,
    pub snoozed_until: Option<DateTime<FixedOffset>>,
    /// False while a full-screen app, a game or a presentation is running.
    pub accepts_notifications: bool,
    pub quiz_open: bool,
}

/// Whether the timer may open the quiz window now.
pub fn should_show(ctx: &PopupContext, settings: &Settings) -> bool {
    let interval = TimeDelta::minutes(settings.popup_interval_min.into());
    ctx.card_available
        && ctx
            .last_closed_at
            .is_none_or(|closed| ctx.now >= closed + interval)
        && ctx.snoozed_until.is_none_or(|until| ctx.now >= until)
        && !settings
            .quiet_hours
            .is_some_and(|quiet| quiet.contains(ctx.now.time()))
        && ctx.accepts_notifications
        && !ctx.quiz_open
}
