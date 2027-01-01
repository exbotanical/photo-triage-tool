// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Near-duplicate groups within one owner's bursts, copy groups across owners, and the keeper
//! ranking inside each group.

use std::cmp::Reverse;

use chrono::{NaiveDateTime, TimeDelta};
use image_hasher::ImageHash;

use crate::engine::config::Similar;
use crate::engine::model::GroupKind;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub owner: String,
    pub capture: NaiveDateTime,
    pub phash: Vec<u8>,
    pub pixels: u64,
    pub laplacian: f64,
    pub size: u64,
    pub dud: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimilarGroup {
    pub kind: GroupKind,
    /// Indices into the candidates, best first.
    pub ranked: Vec<usize>,
}

pub fn groups(candidates: &[Candidate], config: &Similar) -> Vec<SimilarGroup> {
    let mut sets = DisjointSets::new(candidates.len());
    link_near(candidates, config, &mut sets);
    let mut groups = collect(&mut sets, GroupKind::Near);
    let grouped: Vec<bool> = membership(candidates.len(), &groups);
    let mut copies = DisjointSets::new(candidates.len());
    link_copies(candidates, config, &grouped, &mut copies);
    groups.extend(collect(&mut copies, GroupKind::Copy));
    for group in &mut groups {
        group
            .ranked
            .sort_by_key(|&index| rank_key(&candidates[index]));
    }
    groups
}

/// Within each owner's chains of captures no more than `chain_gap_seconds` apart, links every
/// pair whose pHash distance is at most `near_distance`.
fn link_near(candidates: &[Candidate], config: &Similar, sets: &mut DisjointSets) {
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by(|&a, &b| {
        (&candidates[a].owner, candidates[a].capture)
            .cmp(&(&candidates[b].owner, candidates[b].capture))
    });
    let gap = TimeDelta::seconds(config.chain_gap_seconds);
    let mut chain: Vec<usize> = Vec::new();
    for index in order {
        let breaks = chain.last().is_some_and(|&last| {
            candidates[last].owner != candidates[index].owner
                || candidates[index].capture - candidates[last].capture > gap
        });
        if breaks {
            chain.clear();
        }
        for &other in &chain {
            if distance(&candidates[other], &candidates[index]) <= Some(config.near_distance) {
                sets.union(other, index);
            }
        }
        chain.push(index);
    }
}

/// Links captures of different owners within `copy_window_seconds` whose pHash distance is at
/// most `copy_distance`, skipping candidates already in a near-duplicate group.
fn link_copies(
    candidates: &[Candidate],
    config: &Similar,
    grouped: &[bool],
    sets: &mut DisjointSets,
) {
    let mut order: Vec<usize> = (0..candidates.len()).filter(|&i| !grouped[i]).collect();
    order.sort_by_key(|&index| candidates[index].capture);
    let window = TimeDelta::seconds(config.copy_window_seconds);
    for (position, &index) in order.iter().enumerate() {
        for &other in &order[position + 1..] {
            if candidates[other].capture - candidates[index].capture > window {
                break;
            }
            if candidates[other].owner != candidates[index].owner
                && distance(&candidates[index], &candidates[other]) <= Some(config.copy_distance)
            {
                sets.union(index, other);
            }
        }
    }
}

fn distance(a: &Candidate, b: &Candidate) -> Option<u32> {
    let a = ImageHash::<Vec<u8>>::from_bytes(&a.phash).ok()?;
    let b = ImageHash::<Vec<u8>>::from_bytes(&b.phash).ok()?;
    Some(a.dist(&b))
}

/// Duds last, then more pixels, sharper (variances within about 10 % tie), larger, earlier.
fn rank_key(
    candidate: &Candidate,
) -> (
    bool,
    Reverse<u64>,
    Reverse<i64>,
    Reverse<u64>,
    NaiveDateTime,
) {
    (
        candidate.dud,
        Reverse(candidate.pixels),
        Reverse(sharpness_bucket(candidate.laplacian)),
        Reverse(candidate.size),
        candidate.capture,
    )
}

/// Buckets 10 % wide on a logarithmic scale, so two variances within about 10 % usually share one.
fn sharpness_bucket(laplacian: f64) -> i64 {
    let bucket = (laplacian.max(1.0).ln() / 1.1_f64.ln()).floor();
    format!("{bucket:.0}").parse().unwrap_or(0)
}

fn collect(sets: &mut DisjointSets, kind: GroupKind) -> Vec<SimilarGroup> {
    let mut by_root: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for index in 0..sets.parent.len() {
        by_root.entry(sets.find(index)).or_default().push(index);
    }
    by_root
        .into_values()
        .filter(|members| members.len() > 1)
        .map(|ranked| SimilarGroup { kind, ranked })
        .collect()
}

fn membership(count: usize, groups: &[SimilarGroup]) -> Vec<bool> {
    let mut grouped = vec![false; count];
    for index in groups.iter().flat_map(|group| &group.ranked) {
        grouped[*index] = true;
    }
    grouped
}

struct DisjointSets {
    parent: Vec<usize>,
}

impl DisjointSets {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count).collect(),
        }
    }

    fn find(&mut self, index: usize) -> usize {
        let mut root = index;
        while self.parent[root] != root {
            root = self.parent[root];
        }
        let mut current = index;
        while self.parent[current] != root {
            let next = self.parent[current];
            self.parent[current] = root;
            current = next;
        }
        root
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.parent[b.max(a)] = a.min(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> NaiveDateTime {
        NaiveDateTime::parse_from_str("2024-07-12 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap()
            + TimeDelta::seconds(seconds)
    }

    fn candidate(owner: &str, seconds: i64, hash: u64) -> Candidate {
        Candidate {
            owner: owner.into(),
            capture: at(seconds),
            phash: hash.to_be_bytes().to_vec(),
            pixels: 12_000_000,
            laplacian: 100.0,
            size: 1000,
            dud: false,
        }
    }

    #[test]
    fn bursts_group_by_hash_within_a_chain_and_copies_group_across_owners() {
        let candidates = vec![
            candidate("A", 0, 0),               // 0: burst
            candidate("A", 20, 0b111),          // 1: 3 bits from 0
            candidate("A", 45, 0b1111_1111),    // 2: chain continues, 8 bits from 0
            candidate("A", 200, 0),             // 3: new chain, alone
            candidate("A", 1000, u64::MAX),     // 4: copy of 5
            candidate("B", 1001, u64::MAX - 1), // 5
            candidate("C", 1010, u64::MAX),     // 6: outside the copy window
            candidate("A", 5000, 0),            // 7: unrelated hash 0 but far in time
            candidate("A", 5010, u64::MAX),     // 8: same chain as 7 but far in hash
        ];
        let groups = groups(&candidates, &Similar::default());
        assert_eq!(
            groups,
            [
                SimilarGroup {
                    kind: GroupKind::Near,
                    ranked: vec![0, 1, 2]
                },
                SimilarGroup {
                    kind: GroupKind::Copy,
                    ranked: vec![4, 5]
                },
            ]
        );
    }

    #[test]
    fn the_keeper_is_not_a_dud_then_largest_then_sharpest() {
        let mut dud = candidate("A", 0, 0);
        dud.dud = true;
        dud.pixels = 50_000_000;
        let mut small = candidate("A", 1, 0);
        small.pixels = 1_000_000;
        let mut blurry = candidate("A", 2, 0);
        blurry.laplacian = 20.0;
        let mut similar_sharpness_larger = candidate("A", 3, 0);
        similar_sharpness_larger.laplacian = 98.0;
        similar_sharpness_larger.size = 5000;
        let candidates = vec![
            dud,
            small,
            blurry,
            candidate("A", 4, 0),
            similar_sharpness_larger,
        ];
        let groups = groups(&candidates, &Similar::default());
        assert_eq!(groups[0].ranked, [4, 3, 2, 1, 0]);
    }
}
