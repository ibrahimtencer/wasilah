use crate::matching::Match;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use {
    //decayed count of uses as of `updated`
    pub score: f64,
    //Unix seconds
    pub updated: i64,
}

const HALF_LIFE_SECONDS: f64 = 3.0 * 86400.0;

//abbreviation habits change more slowly than what is used day to day
const LEARNED_HALF_LIFE_SECONDS: f64 = 14.0 * 86400.0;

//one pick of an item under a query lifts a prefix match over another item's exact title for that query; a fuzzy match takes a few picks
pub const MAX_LEARNED_BOOST: u32 = 750;

//below the gap between the best non-exact match (750) and an exact match (1000), so usage cannot lift another item over an exact title match
pub const MAX_BOOST: u32 = 240;

fn decayed(used: &Use, now: i64, half_life: f64) -> f64 {
    used.score * 0.5f64.powf((now - used.updated).max(0) as f64 / half_life)
}

pub fn current(used: &Use, now: i64) -> f64 {
    decayed(used, now, HALF_LIFE_SECONDS)
}

pub fn record(used: Option<&Use>, now: i64) -> Use {
    Use { score: used.map_or(0.0, |used| current(used, now)) + 1.0, updated: now }
}

pub fn learned_current(used: &Use, now: i64) -> f64 {
    decayed(used, now, LEARNED_HALF_LIFE_SECONDS)
}

pub fn learn(used: Option<&Use>, now: i64) -> Use {
    //records one pick of an item under a typed query
    Use { score: used.map_or(0.0, |used| learned_current(used, now)) + 1.0, updated: now }
}

pub fn learned_boost(total: f64) -> u32 {
    //the rank added for the decayed picks of an item under the typed query
    (f64::from(MAX_LEARNED_BOOST) * (1.0 - (-total / 1.5).exp())).round() as u32
}

pub fn boost(used: Option<&Use>, now: i64) -> u32 {
    used.map_or(0, |used| (f64::from(MAX_BOOST) * (1.0 - (-current(used, now) / 3.0).exp())).round() as u32)
}

pub fn rank(found: &Match, penalty: u32, used: Option<&Use>, now: i64) -> u32 {
    //the score results are sorted by; the penalty lowers matches on secondary fields such as keywords
    found.score().saturating_sub(penalty) + boost(used, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::{Options, match_name};

    const DAY: i64 = 86400;

    fn daily(days: std::ops::Range<i64>) -> Option<Use> {
        days.fold(None, |used, day| Some(record(used.as_ref(), day * DAY)))
    }

    #[test]
    fn recent_use_outweighs_an_old_habit_within_days() {
        let old_habit = daily(0..90).unwrap();
        let new_habit = daily(90..95).unwrap();
        assert!(boost(Some(&new_habit), 95 * DAY) > boost(Some(&old_habit), 95 * DAY));
        assert!(boost(Some(&old_habit), 90 * DAY) > boost(daily(89..90).as_ref(), 90 * DAY));
        assert_eq!(boost(None, 0), 0);
    }

    #[test]
    fn usage_never_beats_an_exact_title_match() {
        let options = Options { fuzzy: true, initials: true };
        let heavy = daily(0..365).map(|used| Use { score: used.score * 100.0, ..used });
        let popular = rank(&match_name("files", "Files Manager", &options).unwrap(), 0, heavy.as_ref(), 365 * DAY);
        let exact = rank(&match_name("files", "Files", &options).unwrap(), 0, None, 365 * DAY);
        assert!(exact > popular);
    }

    #[test]
    fn one_pick_under_a_query_beats_an_exact_title_but_fuzzy_needs_several() {
        let options = Options { fuzzy: true, initials: true };
        let exact = rank(&match_name("files", "Files", &options).unwrap(), 0, None, 0);
        let picked = |name: &str, picks: i64| rank(&match_name("files", name, &options).unwrap(), 0, daily(0..picks).as_ref(), picks * DAY) + learned_boost((0..picks).fold(None, |used, day| Some(learn(used.as_ref(), day * DAY))).map_or(0.0, |used| learned_current(&used, picks * DAY)));
        assert!(picked("Files Manager", 1) > exact);
        assert!(picked("Fidels Bicycles", 1) < exact);
        assert!(picked("Fidels Bicycles", 5) > exact);
        assert_eq!(learned_boost(0.0), 0);
    }

    #[test]
    fn usage_reorders_matches_of_different_kinds() {
        let options = Options { fuzzy: true, initials: true };
        let used = daily(0..10);
        let habit = rank(&match_name("fi", "Open Files", &options).unwrap(), 0, used.as_ref(), 10 * DAY);
        let prefix = rank(&match_name("fi", "Firefox", &options).unwrap(), 0, None, 10 * DAY);
        assert!(habit > prefix);
    }
}
