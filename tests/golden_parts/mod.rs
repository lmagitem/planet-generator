//! Lists generated output part by part, so that a changed golden hash can be
//! traced to the fields that changed.
//!
//! A part is a field path with the array indices left out, for example
//! `hex.contents[].all_objects[].object.Star.mass`: every star mass of a case.
//! `parts.txt` holds, for each part and each case, how many values there are
//! and a short hash over all of them. The golden file stays the reference for
//! what the output must be; this table only explains a difference.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Relative, because Cargo runs a test in the folder of its package.
pub const PARTS_PATH: &str = "tests/golden_parts/parts.txt";

/// The artifacts in the order in which they are generated. Changes are reported
/// in this order, since a change in one stage usually changes the later ones.
const STAGES: [&str; 6] = [
    "universe",
    "neighborhood",
    "galaxy",
    "division",
    "hex",
    "system",
];

/// Copies of values that are already listed under `hex`: each counts as one part.
const COPIES: [&str; 2] = ["galaxy.hexes", "system"];

/// The longest list of changes printed for one case.
const MAX_REPORTED_CHANGES: usize = 40;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// How many values a part has, and a short hash over them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Part {
    count: usize,
    hash: u32,
}

/// The parts of one case, by field path.
pub type Parts = BTreeMap<String, Part>;

/// Adds up the values of a case while its artifacts are generated.
#[derive(Default)]
pub struct PartsBuilder {
    values: BTreeMap<String, (usize, u64)>,
}

impl PartsBuilder {
    /// Adds an artifact, given as JSON. The elements of a list are added one by
    /// one under the same name, so a list of hexes and a single hex share parts.
    pub fn add(&mut self, name: &str, json: &str) {
        let artifact: Value =
            serde_json::from_str(json).expect("A generated artifact should be valid JSON.");
        let mut path = name.to_string();
        match &artifact {
            Value::Array(items) if !items.is_empty() => {
                for (index, item) in items.iter().enumerate() {
                    self.walk(&mut path, at_index(FNV_OFFSET_BASIS, index), item);
                }
            }
            single => self.walk(&mut path, FNV_OFFSET_BASIS, single),
        }
    }

    /// `position` is a hash of the array indices that lead to `value`: moving a
    /// planet to another system is a change even if its own values stay the same.
    fn walk(&mut self, path: &mut String, position: u64, value: &Value) {
        let length = path.len();
        match value {
            _ if COPIES.contains(&path.as_str()) => self.record(path, position, value),
            Value::Object(fields) if !fields.is_empty() => {
                for (name, field) in fields {
                    path.push('.');
                    path.push_str(name);
                    self.walk(path, position, field);
                    path.truncate(length);
                }
            }
            Value::Array(items) if !items.is_empty() => {
                path.push_str("[]");
                for (index, item) in items.iter().enumerate() {
                    self.walk(path, at_index(position, index), item);
                }
                path.truncate(length);
            }
            _ => self.record(path, position, value),
        }
    }

    fn record(&mut self, path: &str, position: u64, value: &Value) {
        if !self.values.contains_key(path) {
            self.values.insert(path.to_string(), (0, FNV_OFFSET_BASIS));
        }
        if let Some((count, hash)) = self.values.get_mut(path) {
            *count += 1;
            *hash = fnv1a(*hash, &position.to_le_bytes());
            *hash = fnv1a(*hash, value.to_string().as_bytes());
        }
    }

    pub fn finish(self) -> Parts {
        self.values
            .into_iter()
            .map(|(path, (count, hash))| {
                let hash = (hash ^ (hash >> 32)) as u32;
                (path, Part { count, hash })
            })
            .collect()
    }
}

/// Continues an FNV-1a (64-bit) hash with the given bytes.
fn fnv1a(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn at_index(position: u64, index: usize) -> u64 {
    fnv1a(position, &(index as u64).to_le_bytes())
}

/// Describes what changed between two listings of the same case, one line per
/// change, or says that every part is the same.
pub fn describe_changes(before: &Parts, now: &Parts) -> String {
    let all: BTreeSet<&str> = before
        .keys()
        .chain(now.keys())
        .map(String::as_str)
        .collect();
    let changed: BTreeSet<&str> = all
        .iter()
        .copied()
        .filter(|path| before.get(*path) != now.get(*path))
        .collect();
    if changed.is_empty() {
        return "  every part has the same values: only the order of the fields or of the \
                artifacts, or the way a value is written, changed"
            .to_string();
    }

    let mut lines: Vec<(usize, String)> = Vec::new();
    let mut reported_groups = BTreeSet::new();
    for path in &changed {
        let group = widest_changed_group(path, &all, &changed);
        if group.is_some_and(|prefix| !reported_groups.insert(prefix)) {
            continue;
        }
        let stage = STAGES
            .iter()
            .position(|stage| path.split(['.', '[']).next() == Some(*stage))
            .unwrap_or(STAGES.len());
        let line = match group {
            Some(prefix) => {
                let parts: Vec<&str> = all
                    .iter()
                    .copied()
                    .filter(|p| is_below(p, prefix))
                    .collect();
                let same_counts = parts
                    .iter()
                    .all(|p| before.get(*p).map(|b| b.count) == now.get(*p).map(|n| n.count));
                format!(
                    "    {prefix}: all {} parts of it{}",
                    parts.len(),
                    if same_counts {
                        ""
                    } else {
                        ", and how many values they have"
                    }
                )
            }
            None => match (before.get(*path), now.get(*path)) {
                (Some(b), Some(n)) if b.count == n.count => {
                    format!("    {path}: at least one of {} value(s)", n.count)
                }
                (Some(b), Some(n)) => {
                    format!("    {path}: {} value(s) before, {} now", b.count, n.count)
                }
                (Some(b), None) => format!("    {path}: gone, {} value(s) before", b.count),
                (None, _) => format!("    {path}: new"),
            },
        };
        lines.push((stage, line));
    }
    // Stable, so the paths stay in alphabetical order within a stage.
    lines.sort_by_key(|(stage, _)| *stage);

    let mut report = format!(
        "  {} of {} parts changed, earliest stage first:",
        changed.len(),
        all.len()
    );
    for (_, line) in lines.iter().take(MAX_REPORTED_CHANGES) {
        report.push('\n');
        report.push_str(line);
    }
    if lines.len() > MAX_REPORTED_CHANGES {
        report.push_str(&format!(
            "\n    ... and {} more",
            lines.len() - MAX_REPORTED_CHANGES
        ));
    }
    report
}

/// The shortest prefix of `path` below which there are several parts and all of
/// them changed.
fn widest_changed_group<'a>(
    path: &'a str,
    all: &BTreeSet<&str>,
    changed: &BTreeSet<&str>,
) -> Option<&'a str> {
    path.match_indices(['.', '['])
        .map(|(end, _)| &path[..end])
        .find(|prefix| {
            let mut below = all.iter().filter(|p| is_below(p, prefix)).peekable();
            below.peek().is_some() && below.all(|p| changed.contains(p))
        })
        .filter(|prefix| all.iter().filter(|p| is_below(p, prefix)).count() > 1)
}

fn is_below(path: &str, prefix: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|rest| rest.starts_with(['.', '[']))
}

/// Writes the table: one line per part, one column per case.
pub fn format_table(cases: &BTreeMap<String, Parts>) -> String {
    let mut table = String::from(
        "# What tests/determinism.rs generates, part by part: <number of values>:<hash>, or - if\n\
         # a case has no such part. Written together with tests/golden/determinism.txt.\n",
    );
    table.push_str("part");
    for case in cases.keys() {
        table.push(' ');
        table.push_str(case);
    }
    table.push('\n');
    let paths: BTreeSet<&String> = cases.values().flat_map(Parts::keys).collect();
    for path in paths {
        table.push_str(path);
        for parts in cases.values() {
            match parts.get(path) {
                Some(Part { count, hash }) => table.push_str(&format!(" {count}:{hash:08x}")),
                None => table.push_str(" -"),
            }
        }
        table.push('\n');
    }
    table
}

pub fn parse_table(table: &str) -> BTreeMap<String, Parts> {
    let mut lines = table.lines().filter(|line| !line.starts_with('#'));
    let names: Vec<&str> = lines
        .next()
        .map(|header| header.split(' ').skip(1).collect())
        .unwrap_or_default();
    let mut cases: BTreeMap<String, Parts> = names
        .iter()
        .map(|name| ((*name).to_string(), Parts::new()))
        .collect();
    for line in lines {
        let mut columns = line.split(' ');
        let path = columns.next().unwrap_or_default();
        for (name, column) in names.iter().zip(columns) {
            if column == "-" {
                continue;
            }
            let part = column
                .split_once(':')
                .and_then(|(count, hash)| {
                    Some(Part {
                        count: count.parse().ok()?,
                        hash: u32::from_str_radix(hash, 16).ok()?,
                    })
                })
                .unwrap_or_else(|| panic!("Malformed entry {column:?} in the line of {path}."));
            if let Some(parts) = cases.get_mut(*name) {
                parts.insert(path.to_string(), part);
            }
        }
    }
    cases
}

fn parts_of(artifacts: &[(&str, &str)]) -> Parts {
    let mut builder = PartsBuilder::default();
    for (name, json) in artifacts {
        builder.add(name, json);
    }
    builder.finish()
}

#[test]
fn a_changed_value_is_named_and_its_neighbors_are_not() {
    let before = parts_of(&[
        ("galaxy", r#"{"age":10.5,"name":"A"}"#),
        ("hex", r#"[{"stars":[{"mass":1.0,"radius":2.0}]}]"#),
    ]);
    let now = parts_of(&[
        ("galaxy", r#"{"age":10.5,"name":"A"}"#),
        ("hex", r#"[{"stars":[{"mass":1.1,"radius":2.0}]}]"#),
    ]);
    assert_eq!(
        describe_changes(&before, &now),
        "  1 of 4 parts changed, earliest stage first:\n    \
         hex.stars[].mass: at least one of 1 value(s)"
    );
}

#[test]
fn an_added_object_is_reported_once_and_after_earlier_stages() {
    let before = parts_of(&[
        (
            "hex",
            r#"[{"index":7,"stars":[{"mass":1.0,"radius":2.0}]}]"#,
        ),
        ("galaxy", r#"{"age":10.5,"name":"A"}"#),
    ]);
    let now = parts_of(&[
        (
            "hex",
            r#"[{"index":7,"stars":[{"mass":1.0,"radius":2.0},{"mass":3.0,"radius":4.0}]}]"#,
        ),
        ("galaxy", r#"{"age":10.6,"name":"A"}"#),
    ]);
    assert_eq!(
        describe_changes(&before, &now),
        "  3 of 5 parts changed, earliest stage first:\n    \
         galaxy.age: at least one of 1 value(s)\n    \
         hex.stars: all 2 parts of it, and how many values they have"
    );
}

#[test]
fn moving_a_value_to_another_parent_is_a_change() {
    let before = parts_of(&[("hex", r#"[{"stars":[1,2]},{"stars":[3]}]"#)]);
    let now = parts_of(&[("hex", r#"[{"stars":[1]},{"stars":[2,3]}]"#)]);
    assert_ne!(before, now);
}

#[test]
fn a_changed_field_order_is_not_blamed_on_a_part() {
    let before = parts_of(&[("galaxy", r#"{"age":10.5,"name":"A"}"#)]);
    let now = parts_of(&[("galaxy", r#"{"name":"A","age":10.5}"#)]);
    assert!(describe_changes(&before, &now).contains("every part has the same values"));
}

#[test]
fn the_table_survives_being_written_and_read() {
    let mut cases = BTreeMap::new();
    cases.insert("one".to_string(), parts_of(&[("galaxy", r#"{"age":1}"#)]));
    cases.insert("two".to_string(), parts_of(&[("hex", r#"[[],[4,5]]"#)]));
    assert_eq!(parse_table(&format_table(&cases)), cases);
}
