use davandi_history::db::{PlanningItem, Status};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Similarity {
    Same,
    Similar,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Match {
    post_id: i64,
    version_id: i64,
    status: Status,
    at: Option<String>,
    similarity: Similarity,
}

/// A warning, never a publication rule. Compare adjacent triples of Unicode
/// characters so a small edit, including in a language without spaces, can match.
struct Text {
    normal: String,
    triples: HashSet<[char; 3]>,
}

impl Text {
    fn new(text: &str) -> Self {
        let normal = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let chars = normal.chars().collect::<Vec<_>>();
        let triples = if chars.len() >= 16 {
            chars.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
        } else {
            HashSet::new()
        };
        Self { normal, triples }
    }

    fn compare(&self, other: &Self) -> Option<Similarity> {
        if self.normal == other.normal {
            return Some(Similarity::Same);
        }
        let a = &self.triples;
        let b = &other.triples;
        if a.is_empty() || b.is_empty() {
            return None;
        }
        // Sørensen–Dice similarity of at least 0.85.
        (200 * a.intersection(b).count() >= 85 * (a.len() + b.len())).then_some(Similarity::Similar)
    }
}

pub(super) struct Candidates(Vec<(PlanningItem, Text)>);

impl Candidates {
    pub(super) fn new(items: Vec<PlanningItem>) -> Self {
        Self(
            items
                .into_iter()
                .filter(|i| !i.text.trim().is_empty())
                .map(|mut item| {
                    let text = Text::new(&std::mem::take(&mut item.text));
                    (item, text)
                })
                .collect(),
        )
    }

    pub(super) fn matches(&self, text: &str, exclude: Option<i64>) -> Vec<Match> {
        if text.trim().is_empty() {
            return vec![];
        }
        let target = Text::new(text);
        let mut matches = Vec::new();
        for (item, candidate) in &self.0 {
            if Some(item.version_id) != exclude
                && let Some(similarity) = target.compare(candidate)
            {
                matches.push(Match {
                    post_id: item.post_id,
                    version_id: item.version_id,
                    status: item.status,
                    at: item.at.clone(),
                    similarity,
                });
            }
        }
        matches.sort_by_key(|m| m.similarity != Similarity::Same);
        matches.truncate(3);
        matches
    }
}
