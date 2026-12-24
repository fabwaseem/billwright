// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! When the next recurring invoice falls due, and what period it covers.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Every {
    Week,
    #[default]
    Month,
    Quarter,
    HalfYear,
    Year,
}

/// The `n`th date after `anchor`. Counting from the anchor keeps the 31st from
/// sliding to the 28th for good after February.
pub fn nth(anchor: Date, every: Every, n: i32) -> Option<Date> {
    let span = match every {
        Every::Week => n.checked_mul(7)?.days(),
        Every::Month => n.months(),
        Every::Quarter => n.checked_mul(3)?.months(),
        Every::HalfYear => n.checked_mul(6)?.months(),
        Every::Year => n.years(),
    };
    anchor.checked_add(span).ok()
}

/// First and last day of the service period of the `n`th run.
pub fn period(anchor: Date, every: Every, n: i32) -> Option<(Date, Date)> {
    let start = nth(anchor, every, n)?;
    let end = nth(anchor, every, n + 1)?.yesterday().ok()?;
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn month_ends_stay_month_ends() {
        let a = date(2026, 1, 31);
        let got: Vec<_> = (0..4).map(|n| nth(a, Every::Month, n).unwrap()).collect();
        assert_eq!(
            got,
            [a, date(2026, 2, 28), date(2026, 3, 31), date(2026, 4, 30)]
        );
    }

    #[test]
    fn periods_touch_without_overlap() {
        let a = date(2026, 10, 1);
        assert_eq!(period(a, Every::Month, 0), Some((a, date(2026, 10, 31))));
        assert_eq!(
            period(a, Every::Quarter, 1),
            Some((date(2027, 1, 1), date(2027, 3, 31)))
        );
        assert_eq!(period(a, Every::Week, 0), Some((a, date(2026, 10, 7))));
        assert_eq!(
            period(date(2028, 2, 29), Every::Year, 1).unwrap().0,
            date(2029, 2, 28)
        );
    }

    #[test]
    fn far_future_is_none_not_a_crash() {
        assert_eq!(nth(date(9999, 1, 1), Every::Year, 5), None);
    }
}
