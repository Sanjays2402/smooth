//! What a plan was used for on each day, in money. A service that only tells how much is gone so far is asked again and again, and
//! what has come on top belongs to today.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many days are kept.
const DAYS: i64 = 35;

/// What was used of a limit, and when that starts over, which tells one period from the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Used {
    pub resets_at: i64,
    pub used: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spending {
    days: BTreeMap<String, f64>,
    short: Used,
    long: Used,
}
impl Spending {
    /// Another reading of the short limit and, if it is known, of the long one. The short one tells soon and exactly. The long one knows
    /// what was used while this computer was off.
    pub fn note(&mut self, short: Used, long: Option<Used>, today: Date) {
        let first = *self == Self::default();
        let mut new = if short.resets_at == self.short.resets_at { (short.used - self.short.used).max(0.0) } else { short.used };
        self.short = short;
        if let Some(l) = long.filter(|l| l.resets_at != self.long.resets_at) {
            // On which days the rest of the first reading was used, nobody knows.
            self.long = Used { used: if first { (l.used - new).max(0.0) } else { 0.0 }, ..l };
        }
        self.long.used += new;
        if let Some(missed) = long.map(|l| l.used - self.long.used).filter(|m| *m > 0.0) {
            self.long.used += missed;
            new += missed;
        }
        if new > 0.0 && new.is_finite() {
            *self.days.entry(today.key()).or_default() += new;
        }
        let since = today.add(-DAYS).key();
        self.days.retain(|d, _| *d > since);
    }
    /// The last days since the first one with something on it, `n` at most, today at the end.
    pub fn last(&self, n: usize, today: Date) -> Vec<f32> {
        let first = self.days.keys().next().and_then(|d| Date::parse(d));
        let n = first.map_or(0, |d| (today.days() - d.days() + 1).clamp(1, n as i64));
        (0..n).rev().map(|i| self.days.get(&today.add(-i).key()).map_or(0.0, |v| *v as f32)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(resets_at: i64, used: f64) -> Used {
        Used { resets_at, used }
    }
    #[test]
    fn what_comes_on_top_belongs_to_today() {
        let (mut s, day) = (Spending::default(), Date::new(2026, 12, 31));
        assert!(s.last(14, day).is_empty());
        s.note(at(100, 0.25), Some(at(900, 3.0)), day);
        assert_eq!(s.last(2, day), [0.25], "2.75 were used before, on days nobody knows");
        s.note(at(100, 0.5), Some(at(900, 3.25)), day);
        s.note(at(100, 0.5), Some(at(900, 3.25)), day);
        assert_eq!(s.last(1, day), [0.5], "the same answer twice counts once");
        // The next five hours, on the next day.
        s.note(at(200, 0.25), Some(at(900, 3.5)), day.add(1));
        assert_eq!(s.last(3, day.add(1)), [0.5, 0.25], "no days from before anything was counted");
        s.note(at(0, 0.0), Some(at(900, 3.5)), day.add(1));
        assert_eq!(s.last(1, day.add(1)), [0.25], "nothing is asked for any more");
    }
    #[test]
    fn the_long_limit_knows_what_was_missed_and_may_lag_behind() {
        let (mut s, day) = (Spending::default(), Date::new(2026, 12, 24));
        s.note(at(100, 0.5), Some(at(900, 0.0)), day);
        assert_eq!(s.last(1, day), [0.5]);
        s.note(at(100, 0.5), Some(at(900, 0.5)), day);
        assert_eq!(s.last(1, day), [0.5], "it has only caught up");
        s.note(at(300, 0.25), Some(at(900, 2.0)), day.add(3));
        assert_eq!(s.last(4, day.add(3)), [0.5, 0.0, 0.0, 1.5], "another 1.25 while the computer was off");
        // A new month starts from nothing.
        s.note(at(400, 0.25), Some(at(1800, 0.25)), day.add(4));
        assert_eq!(s.last(1, day.add(4)), [0.25]);
        s.note(at(400, 0.5), None, day.add(4));
        assert_eq!(s.last(1, day.add(4)), [0.5]);
    }
    #[test]
    fn old_days_are_forgotten() {
        let (mut s, day) = (Spending::default(), Date::new(2026, 1, 1));
        for i in 0..100 {
            s.note(at(i + 1, 1.0), None, day.add(i));
        }
        assert_eq!(s.days.len(), DAYS as usize);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Spending>(&text).unwrap(), s);
    }
}
