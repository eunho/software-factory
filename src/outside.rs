//! What a ticket rests on outside the repository, and how verify proved it.
//!
//! Define writes the list (`outside` in `status.json`), verify the record
//! (`proofs`), and review may weaken the record. Agents write all three, so
//! they are read from plain JSON: another form says nothing, and it never
//! makes the status unreadable. The factory keeps what each accepted pass
//! wrote and opens no real data itself.

use crate::merging::{read_record, record_path};
use crate::proof::{self, Facts, Verdict};
use crate::state::FactoryPaths;
use crate::util::{is_safe_name, now_iso, read_json, write_json};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// The fields of `status.json`.
pub const LIST: &str = "outside";
pub const RECORD: &str = "proofs";

/// How a criterion was proven, as verify says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Real,
    RealData,
    StandIn,
}

impl How {
    fn read(word: &str) -> Option<Self> {
        match word {
            "real" => Some(How::Real),
            "real-data" => Some(How::RealData),
            "stand-in" => Some(How::StandIn),
            _ => None,
        }
    }
}

/// Whether each criterion rests on something outside. `None`: it is not said.
fn list_of(value: &Value) -> Option<BTreeMap<&str, bool>> {
    let is_name = |name: &Value| name.as_str().is_some_and(|name| !name.trim().is_empty());
    let entries = value.as_object()?.iter();
    entries
        .map(|(id, names)| {
            let names = names.as_array().filter(|names| names.iter().all(is_name))?;
            Some((id.as_str(), !names.is_empty()))
        })
        .collect()
}

/// Each criterion of a record: how it was proven, when that is said, and why
/// a stand-in was used.
fn record_of(value: &Value) -> BTreeMap<&str, (Option<How>, Option<String>)> {
    let entries = value.as_object().into_iter().flatten();
    entries
        .map(|(id, entry)| {
            let how = entry.get("how").and_then(Value::as_str).and_then(How::read);
            let why = entry.get("why").and_then(Value::as_str);
            let why = why.map(|why| one_line(why, 300));
            (id.as_str(), (how, why.filter(|why| !why.is_empty())))
        })
        .collect()
}

/// An agent's words on one line, for terminals and the page.
fn one_line(text: &str, most: usize) -> String {
    let plain: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<_> = plain.split_whitespace().collect();
    let line = words.join(" ");
    match line.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

fn shown(id: &str) -> String {
    match one_line(id, 40) {
        name if name.is_empty() => "(no name)".to_string(),
        name => name,
    }
}

/// `AC2` before `AC10`.
fn natural(left: &str, right: &str) -> Ordering {
    fn parts(text: &str) -> Vec<(String, usize, String)> {
        let mut parts = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let digits = rest.find(|c: char| c.is_ascii_digit());
            let (word, from) = rest.split_at(digits.unwrap_or(rest.len()));
            let end = from.find(|c: char| !c.is_ascii_digit());
            let (number, after) = from.split_at(end.unwrap_or(from.len()));
            let number = number.trim_start_matches('0');
            parts.push((word.to_string(), number.len(), number.to_string()));
            rest = after;
        }
        parts
    }
    parts(left).cmp(&parts(right)).then_with(|| left.cmp(right))
}

/// What counts as proven with a stand-in only, one line each for a person;
/// none: nothing does. `Null` stands for what is not on record.
fn rule(list: &Value, verify: &Value, review: &Value) -> Vec<String> {
    let list = list_of(list);
    let (verify, review) = (record_of(verify), record_of(review));
    let mut ids: Vec<&str> = list
        .iter()
        .flat_map(|list| list.keys())
        .chain(verify.keys())
        .chain(review.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ids.sort_by(|left, right| natural(left, right));

    let mut lines = Vec::new();
    if list.is_none() {
        lines.push("It is not on record what the ticket rests on outside".to_string());
    }
    let rests = list
        .as_ref()
        .is_some_and(|list| list.values().any(|rests| *rests));
    let mut unsaid = Vec::new();
    for id in ids {
        let (how, why) = verify.get(id).cloned().unwrap_or_default();
        // Review can only weaken.
        let weakened = review
            .get(id)
            .filter(|(how, _)| *how == Some(How::StandIn))
            .map(|(_, why)| why.clone());
        if weakened.is_some() || how == Some(How::StandIn) {
            let verify_why = why.filter(|_| how == Some(How::StandIn));
            let why = weakened.flatten().or(verify_why);
            lines.push(match why {
                Some(why) => format!("{}: {why}", shown(id)),
                None => format!(
                    "{}: proven with a stand-in only, and no reason was given",
                    shown(id)
                ),
            });
        } else if rests
            && how.is_none()
            && (verify.contains_key(id) || list.as_ref().is_some_and(|list| list.contains_key(id)))
        {
            unsaid.push(shown(id));
        }
    }
    if !unsaid.is_empty() {
        let (ids, were) = (unsaid.join(", "), ["it was", "they were"]);
        let were = were[usize::from(unsaid.len() > 1)];
        lines.push(format!("{ids}: verify did not say how {were} proven"));
    }
    lines
}

/// `merges/<ticket>/outside.json`: the list of the define pass accepted last.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    /// As define wrote it; `null`: it wrote none.
    #[serde(default)]
    list: Value,
    commit: Option<String>,
    at: String,
}

/// Keep the list of an accepted define pass in place of the one before, also
/// when it has none. What another phase writes there changes nothing.
pub fn record_list(facts: &Facts<'_>) -> Result<()> {
    let id = &facts.ticket.id;
    let is = |value: &str, wanted: &str| value.trim().eq_ignore_ascii_case(wanted);
    let Some(status) = facts.status.filter(|status| {
        is_safe_name(id) && is(&status.phase, "define") && is(&status.status, "pass")
    }) else {
        return Ok(());
    };
    let path = record_path(facts.paths, facts.instance, id, "outside");
    let kept = Kept {
        list: status.extra.get(LIST).cloned().unwrap_or_default(),
        commit: facts.head.map(str::to_string),
        at: now_iso(),
    };
    if read_json::<Kept>(&path)
        .is_ok_and(|known| known.list == kept.list && known.commit == kept.commit)
    {
        return Ok(());
    }
    write_json(&path, &kept)
}

/// The record a status carries, as its author wrote it.
pub fn record_in(status: Option<&crate::sdlc::Status>) -> Option<Value> {
    status?.extra.get(RECORD).cloned()
}

/// What counts for a ticket, given the verify pass to go by. An error: a
/// record cannot be read.
pub(crate) fn of_ticket(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    verify: Option<Verdict>,
) -> Result<Vec<String>, String> {
    let list = read_record::<Kept>(&record_path(paths, instance, ticket, "outside"))
        .map_err(|_| "the list of what it rests on outside cannot be read".to_string())?
        .map(|kept| kept.list)
        .unwrap_or_default();
    let review = verdict(paths, instance, ticket, "review")?;
    // An earlier review can still cover the code. Its record is about the
    // verify pass it followed and no other.
    let followed = verify.as_ref().map(|verify| &verify.oid);
    let review = review.filter(|review| followed.is_some() && review.after.as_ref() == followed);
    let record = |verdict: Option<Verdict>| verdict.and_then(|verdict| verdict.proofs);
    Ok(rule(
        &list,
        &record(verify).unwrap_or_default(),
        &record(review).unwrap_or_default(),
    ))
}

pub(crate) fn verdict(
    paths: &FactoryPaths,
    instance: &str,
    ticket: &str,
    phase: &str,
) -> Result<Option<Verdict>, String> {
    read_record(&proof::receipt_path(paths, instance, ticket, phase))
        .map_err(|_| format!("how {phase} judged it cannot be read"))
}

/// What counts as proven with a stand-in only for a commit to be merged. A
/// verify pass that does not cover the commit says nothing about it.
pub fn at_commit(facts: &Facts<'_>, commit: &str) -> Result<Vec<String>, String> {
    let (paths, instance, id) = (facts.paths, facts.instance, &facts.ticket.id);
    let verify = match verdict(paths, instance, id, "verify")? {
        Some(verify) if proof::covers(facts, &verify.oid, commit)? => Some(verify),
        _ => None,
    };
    of_ticket(paths, instance, id, verify)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOT_SAID: &str = "It is not on record what the ticket rests on outside";

    #[track_caller]
    fn lines(list: Value, verify: Value, review: Value, wanted: &[&str]) {
        assert_eq!(rule(&list, &verify, &review), wanted);
    }

    fn stand_in(why: &str) -> Value {
        json!({"how": "stand-in", "why": why})
    }

    #[test]
    fn outside_list_in_another_form_is_not_said() {
        for list in [
            Value::Null,
            json!([]),
            json!("none"),
            json!(1),
            json!({"AC1": "Codex"}),
            json!({"AC1": null}),
            json!({"AC1": [1]}),
            json!({"AC1": [" "]}),
            json!({"AC1": [], "AC2": {"name": "Codex"}}),
        ] {
            let real = json!({"AC1": {"how": "real"}});
            lines(list.clone(), real, Value::Null, &[NOT_SAID]);
            let record = json!({"AC1": stand_in("no"), "AC2": {}});
            lines(list, record, Value::Null, &[NOT_SAID, "AC1: no"]);
        }
    }

    #[test]
    fn outside_list_that_says_nothing_counts_only_a_stand_in() {
        for list in [json!({}), json!({"AC1": [], "AC2": []})] {
            for record in [
                Value::Null,
                json!("real"),
                json!({}),
                json!({"AC1": {"how": "fake"}, "AC9": null}),
                json!({"AC1": {"how": "real"}}),
            ] {
                lines(list.clone(), record, Value::Null, &[]);
            }
            let record = json!({"AC2": stand_in("no")});
            lines(list.clone(), record, Value::Null, &["AC2: no"]);
            let review = json!({"AC1": stand_in("seen"), "AC2": {"how": "?"}});
            lines(list, Value::Null, review, &["AC1: seen"]);
        }
    }

    #[test]
    fn outside_list_that_names_something_counts_all_but_real_proofs() {
        let list = || json!({"AC1": ["Codex"], "AC2": [], "AC10": []});
        for record in [Value::Null, json!([]), json!("real"), json!({})] {
            let all = "AC1, AC2, AC10: verify did not say how they were proven";
            lines(list(), record, Value::Null, &[all]);
        }
        let real =
            json!({"AC1": {"how": "real"}, "AC2": {"how": "real-data"}, "AC10": {"how": "real"}});
        lines(list(), real.clone(), Value::Null, &[]);
        for how in [
            json!("Real"),
            json!("real "),
            json!("yes"),
            json!(true),
            Value::Null,
        ] {
            let mut record = real.clone();
            record["AC2"] = json!({"how": how, "why": "a word of its own"});
            let one = "AC2: verify did not say how it was proven";
            lines(list(), record, Value::Null, &[one]);
        }
        // Only the record has it: the same rule.
        let mut more = real.clone();
        more["AC3"] = json!("real");
        more["ac1"] = json!({"how": "real"});
        let one = "AC3: verify did not say how it was proven";
        lines(list(), more, Value::Null, &[one]);
        let mut mixed = real;
        mixed["AC10"] = stand_in("ten");
        mixed["AC2"] = stand_in("two");
        mixed["AC1"] = json!({});
        let wanted = [
            "AC2: two",
            "AC10: ten",
            "AC1: verify did not say how it was proven",
        ];
        lines(list(), mixed, Value::Null, &wanted);
    }

    #[test]
    fn outside_review_only_weakens() {
        let list = || json!({"AC1": ["Codex"], "AC2": ["Codex"]});
        let verify = || json!({"AC1": {"how": "real"}, "AC2": stand_in("verify's")});
        let review = json!({"AC1": stand_in("review's"), "AC2": {"how": "real"}});
        let wanted = ["AC1: review's", "AC2: verify's"];
        lines(list(), verify(), review, &wanted);
        let review = json!({"AC1": {"how": "stand-in"}, "AC2": {"how": "stand-in"}});
        let none = "AC1: proven with a stand-in only, and no reason was given";
        lines(list(), verify(), review, &[none, "AC2: verify's"]);
        let review = json!({"AC2": stand_in("review's")});
        lines(list(), verify(), review, &["AC2: review's"]);
        // A real proof said twice does not fill in for verify.
        let review = json!({"AC1": {"how": "real"}, "AC2": {"how": "real"}});
        let both = "AC1, AC2: verify did not say how they were proven";
        lines(list(), Value::Null, review, &[both]);
    }

    #[test]
    fn outside_reasons_are_one_short_line() {
        let why = |why: Value| json!({"AC1": {"how": "stand-in", "why": why}});
        let none = "AC1: proven with a stand-in only, and no reason was given";
        for blank in [Value::Null, json!(""), json!(" \n\t"), json!(3), json!([])] {
            lines(json!({}), why(blank), Value::Null, &[none]);
        }
        let many = why(json!(" one\n\ntwo\u{1b}[31m\u{2028}three, four "));
        let one = "AC1: one two [31m three, four";
        lines(json!({}), many, Value::Null, &[one]);
        let long = rule(&json!({}), &why(json!("ä".repeat(301))), &Value::Null);
        assert_eq!(long, [format!("AC1: {}…", "ä".repeat(300))]);
        let fits = rule(&json!({}), &why(json!("ä".repeat(300))), &Value::Null);
        assert_eq!(fits, [format!("AC1: {}", "ä".repeat(300))]);
        let id = format!("A\n{}", "B".repeat(50));
        let named = rule(&json!({}), &json!({id: stand_in("x")}), &Value::Null);
        assert_eq!(named, [format!("A {}…: x", "B".repeat(38))]);
        let blank = json!({"": stand_in("x")});
        lines(json!({}), blank, Value::Null, &["(no name): x"]);
    }

    /// The contract's own example, read as the factory reads a status.
    #[test]
    fn outside_skills_use_the_words_of_the_code() {
        let text = |name: &str| {
            let skill = crate::skills::find_skill(name).unwrap();
            skill.skill_md().unwrap().to_string()
        };
        let contract = text("factory-sdlc-contract");
        let blocks = contract.split("```json\n").skip(1);
        let status = blocks
            .map(|rest| rest.split("```").next().unwrap())
            .filter_map(|block| serde_json::from_str::<crate::sdlc::Status>(block).ok())
            .find(|status| status.extra.contains_key(LIST))
            .expect("an example of a status with a list");
        let list = list_of(&status.extra[LIST]).expect("a said list");
        assert!(list.values().any(|rests| *rests) && list.values().any(|rests| !*rests));
        let proofs = record_in(Some(&status)).expect("a record");
        let record = record_of(&proofs);
        assert!(record.keys().eq(list.keys()), "{record:?}");
        for (id, (how, why)) in &record {
            let how = how.unwrap_or_else(|| panic!("{id}: an unknown word"));
            assert_eq!(how == How::StandIn, why.is_some(), "{id}");
        }
        for (name, words) in [
            (
                "factory-sdlc-contract",
                &["real", "real-data", "stand-in"][..],
            ),
            ("factory-define", &[LIST]),
            ("factory-verify", &[RECORD, "real", "real-data", "stand-in"]),
            (
                "factory-review",
                &[RECORD, LIST, "real", "real-data", "stand-in"],
            ),
        ] {
            let text = text(name);
            for word in words {
                assert!(text.contains(&format!("`{word}`")), "{name}: {word}");
            }
        }
        assert!(text("factory-define").contains("\n## Outside dependencies\n"));
    }

    #[test]
    fn outside_criteria_are_in_the_order_people_count() {
        let mut ids = [
            "S1",
            "AC10",
            "AC2",
            "AC1b",
            "AC1",
            "AC02",
            "9",
            "AC",
            "AC99999999999999999999999",
        ];
        ids.sort_by(|left, right| natural(left, right));
        let wanted = [
            "9",
            "AC",
            "AC1",
            "AC1b",
            "AC02",
            "AC2",
            "AC10",
            "AC99999999999999999999999",
            "S1",
        ];
        assert_eq!(ids, wanted);
    }
}
