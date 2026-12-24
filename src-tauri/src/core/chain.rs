// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The tamper-evident log. Every entry's hash covers the entry and the hash before it.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const START: &str = "billwright-log-v1";

/// Facts recorded with an entry. A sorted map, so the same facts always hash the same.
pub type Facts = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub seq: i64,
    pub at: String,
    pub event: String,
    pub subject: String,
    pub facts: Facts,
    pub prev: String,
    pub hash: String,
}

pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn digest(e: &Entry) -> String {
    // A JSON array keeps the fields apart, so text cannot be moved between them.
    let body = serde_json::json!([e.prev, e.seq, e.at, e.event, e.subject, e.facts]).to_string();
    sha(body.as_bytes())
}

pub fn seal(prev: Option<&Entry>, at: &str, event: &str, subject: &str, facts: Facts) -> Entry {
    let mut e = Entry {
        seq: prev.map_or(1, |p| p.seq + 1),
        at: at.into(),
        event: event.into(),
        subject: subject.into(),
        facts,
        prev: prev.map_or_else(|| sha(START.as_bytes()), |p| p.hash.clone()),
        hash: String::new(),
    };
    e.hash = digest(&e);
    e
}

/// The first entry that does not fit, with the reason.
pub fn verify(entries: &[Entry]) -> Result<(), (i64, &'static str)> {
    let mut prev = sha(START.as_bytes());
    for (i, e) in entries.iter().enumerate() {
        if e.seq != i as i64 + 1 {
            return Err((e.seq, "An entry before this one is missing"));
        }
        if e.prev != prev {
            return Err((e.seq, "This entry does not follow the one before it"));
        }
        if e.hash != digest(e) {
            return Err((e.seq, "This entry was changed after it was written"));
        }
        prev.clone_from(&e.hash);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(n: usize) -> Vec<Entry> {
        let mut v: Vec<Entry> = vec![];
        for i in 0..n {
            let f = Facts::from([("gross".into(), format!("{i}.00"))]);
            let e = seal(
                v.last(),
                "2026-11-03T10:00:00Z",
                "issued",
                &format!("RE-{i}"),
                f,
            );
            v.push(e);
        }
        v
    }

    #[test]
    fn an_untouched_log_verifies() {
        assert_eq!(verify(&chain(20)), Ok(()));
        assert_eq!(verify(&[]), Ok(()));
    }

    #[test]
    fn any_change_is_found_where_it_happened() {
        let mut v = chain(9);
        v[4].facts.insert("gross".into(), "9.99".into());
        assert_eq!(verify(&v).unwrap_err().0, 5);
        let mut v = chain(9);
        v[2].subject = "RE-99".into();
        assert_eq!(verify(&v).unwrap_err().0, 3);
        let mut v = chain(9);
        v.remove(3);
        assert_eq!(verify(&v).unwrap_err().0, 5);
        let mut v = chain(9);
        v.swap(1, 2);
        assert!(verify(&v).is_err());
    }

    #[test]
    fn rehashing_one_entry_breaks_the_next() {
        let mut v = chain(6);
        v[2].facts.insert("gross".into(), "1.00".into());
        v[2].hash = digest(&v[2]);
        assert_eq!(verify(&v).unwrap_err().0, 4);
    }
}
