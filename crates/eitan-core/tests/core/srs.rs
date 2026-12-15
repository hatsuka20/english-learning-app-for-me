use eitan_core::srs::{Rating, SchedulerConfig, SrsState, schedule};

const CFG: SchedulerConfig = SchedulerConfig {
    desired_retention: 0.9,
    max_interval_days: 365,
};

fn interval(prev: Option<SrsState>, rating: Rating, elapsed: u32, cfg: SchedulerConfig) -> u32 {
    schedule(prev, rating, elapsed, &cfg).unwrap().interval_days
}

#[test]
fn intervals_are_ordered_by_rating_for_new_and_reviewed_cards() {
    let reviewed = schedule(None, Rating::Good, 0, &CFG).unwrap();
    for (prev, elapsed) in [(None, 0), (Some(reviewed.state), reviewed.interval_days)] {
        let again = interval(prev, Rating::Again, elapsed, CFG);
        let good = interval(prev, Rating::Good, elapsed, CFG);
        let easy = interval(prev, Rating::Easy, elapsed, CFG);
        assert!(
            1 <= again && again <= good && good <= easy,
            "{again} {good} {easy}"
        );
        assert!(again < easy);
    }
}

#[test]
fn repeated_good_grows_the_interval_up_to_the_maximum() {
    let mut state = None;
    let mut previous = 0;
    for _ in 0..12 {
        let update = schedule(state, Rating::Good, previous, &CFG).unwrap();
        assert!(
            update.interval_days > previous || update.interval_days == CFG.max_interval_days,
            "{previous} -> {}",
            update.interval_days
        );
        state = Some(update.state);
        previous = update.interval_days;
    }
    assert_eq!(previous, CFG.max_interval_days);
}

#[test]
fn again_shortens_a_grown_interval() {
    let mut state = None;
    let mut days = 0;
    for _ in 0..4 {
        let update = schedule(state, Rating::Good, days, &CFG).unwrap();
        (state, days) = (Some(update.state), update.interval_days);
    }
    assert!(interval(state, Rating::Again, days, CFG) < days);
}

#[test]
fn interval_respects_the_configured_maximum() {
    let cfg = SchedulerConfig {
        max_interval_days: 30,
        ..CFG
    };
    let state = SrsState {
        stability: 2000.0,
        difficulty: 3.0,
        stability_fast: 2000.0,
    };
    assert_eq!(interval(Some(state), Rating::Easy, 2000, cfg), 30);
}

#[test]
fn higher_retention_gives_shorter_intervals() {
    let state = Some(SrsState {
        stability: 50.0,
        difficulty: 5.0,
        stability_fast: 50.0,
    });
    let strict = SchedulerConfig {
        desired_retention: 0.95,
        ..CFG
    };
    let loose = SchedulerConfig {
        desired_retention: 0.80,
        ..CFG
    };
    assert!(interval(state, Rating::Good, 50, strict) < interval(state, Rating::Good, 50, loose));
}
