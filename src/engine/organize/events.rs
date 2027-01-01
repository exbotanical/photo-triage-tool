// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Proposed events: runs of captures without a long gap, labeled with their most frequent place.

use std::collections::{BTreeSet, HashMap};

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};

use crate::engine::config::Events;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    /// Indices into the captures, in capture order.
    pub members: Vec<usize>,
    pub start: NaiveDate,
    pub end: NaiveDate,
    /// `City-CC` of the most frequent place, or empty when no member has a place.
    pub label: String,
}

/// Clusters `captures` (local time and place label `City, CC`) by gaps longer than
/// `gap_hours`, and proposes each cluster that spans `min_days` days or holds `min_assets`.
pub fn propose(captures: &[(NaiveDateTime, Option<String>)], config: &Events) -> Vec<Proposal> {
    let mut order: Vec<usize> = (0..captures.len()).collect();
    order.sort_by_key(|&index| captures[index].0);
    let gap = TimeDelta::minutes(hours_to_minutes(config.gap_hours));
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    for index in order {
        match clusters.last_mut() {
            Some(cluster)
                if cluster
                    .last()
                    .is_some_and(|&last| captures[index].0 - captures[last].0 <= gap) =>
            {
                cluster.push(index);
            }
            _ => clusters.push(vec![index]),
        }
    }
    clusters
        .into_iter()
        .filter(|members| qualifies(members, captures, config))
        .map(|members| proposal(members, captures))
        .collect()
}

fn hours_to_minutes(hours: f64) -> i64 {
    format!("{:.0}", hours * 60.0).parse().unwrap_or(480)
}

fn qualifies(
    members: &[usize],
    captures: &[(NaiveDateTime, Option<String>)],
    config: &Events,
) -> bool {
    let days: BTreeSet<NaiveDate> = members.iter().map(|&i| captures[i].0.date()).collect();
    days.len() >= usize::try_from(config.min_days).unwrap_or(usize::MAX)
        || members.len() >= config.min_assets
}

fn proposal(members: Vec<usize>, captures: &[(NaiveDateTime, Option<String>)]) -> Proposal {
    let start = captures[members[0]].0.date();
    let end = captures[members[members.len() - 1]].0.date();
    Proposal {
        label: most_frequent_place(&members, captures)
            .map(label)
            .unwrap_or_default(),
        members,
        start,
        end,
    }
}

fn most_frequent_place<'a>(
    members: &[usize],
    captures: &'a [(NaiveDateTime, Option<String>)],
) -> Option<&'a str> {
    let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
    for (position, &index) in members.iter().enumerate() {
        if let Some(place) = captures[index].1.as_deref() {
            counts.entry(place).or_insert((0, position)).0 += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|&(_, (count, first))| (count, std::cmp::Reverse(first)))
        .map(|(place, _)| place)
}

/// `Lisbon, PT` becomes `Lisbon-PT`.
fn label(place: &str) -> String {
    place.split(", ").collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn a_multi_day_run_or_a_large_day_becomes_a_proposal() {
        let lisbon = Some("Lisbon, PT".to_owned());
        let porto = Some("Porto, PT".to_owned());
        let mut captures = vec![
            (at("2024-07-12 18:00"), lisbon.clone()),
            (at("2024-07-13 01:00"), porto.clone()),
            (at("2024-07-13 08:00"), lisbon.clone()),
            (at("2024-07-20 10:00"), None),
        ];
        captures.extend(
            (0..30).map(|minute| (at("2024-08-01 10:00") + TimeDelta::minutes(minute), None)),
        );
        let proposals = propose(&captures, &Events::default());
        assert_eq!(proposals.len(), 2);
        assert_eq!(
            proposals[0],
            Proposal {
                members: vec![0, 1, 2],
                start: day("2024-07-12"),
                end: day("2024-07-13"),
                label: "Lisbon-PT".into()
            }
        );
        assert_eq!(
            (proposals[1].members.len(), proposals[1].label.as_str()),
            (30, "")
        );
    }

    #[test]
    fn a_gap_longer_than_the_limit_splits_a_run() {
        let captures = vec![
            (at("2024-07-12 08:00"), None),
            (at("2024-07-12 16:01"), None),
            (at("2024-07-13 00:03"), None),
        ];
        assert_eq!(propose(&captures, &Events::default()), []);
    }
}
