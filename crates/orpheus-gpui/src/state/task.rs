//! New task helpers matching `app/src/store/task.ts`.

use std::collections::HashSet;

use orpheus_core::agent::IssueRef;
use orpheus_core::hub::Branches;

use super::board::slugify;

pub fn proposed_branch(prompt: &str, issue: Option<&IssueRef>, shell: bool) -> String {
    if shell {
        return "terminal".into();
    }
    let title = prompt.trim().lines().next().unwrap_or("");
    match issue {
        Some(issue) => {
            let prefix = format!("#{} ", issue.number);
            let cleaned = title.strip_prefix(&prefix).unwrap_or(title);
            format!("issue-{}-{}", issue.number, slugify(cleaned))
        }
        None => slugify(title),
    }
}

#[derive(Debug, Clone)]
pub struct BaseRow {
    pub name: String,
    pub note: &'static str,
}

pub struct BaseRows {
    pub top: Vec<BaseRow>,
    pub older: Vec<BaseRow>,
}

pub fn base_rows(branches: &Branches, query: &str, picked: &str) -> BaseRows {
    let q = query.trim().to_lowercase();
    let rank = |b: &str| -> u8 {
        if branches.default.as_deref() == Some(b) {
            0
        } else if branches.current.as_deref() == Some(b) {
            1
        } else {
            2
        }
    };
    let mut matching: Vec<&String> = branches
        .all
        .iter()
        .filter(|b| b.to_lowercase().contains(&q))
        .collect();
    matching.sort_by_key(|b| rank(b));

    let older_set: HashSet<&str> = branches.older.iter().map(String::as_str).collect();
    let mut top = Vec::new();
    let mut older = Vec::new();
    for name in matching {
        let note = if branches.default.as_deref() == Some(name.as_str()) {
            "default"
        } else if branches.current.as_deref() == Some(name.as_str()) {
            "checked out"
        } else {
            ""
        };
        let row = BaseRow {
            name: name.clone(),
            note,
        };
        if older_set.contains(name.as_str()) && name != picked {
            older.push(row);
        } else {
            top.push(row);
        }
    }
    BaseRows { top, older }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposes_branch_from_prompt_or_issue() {
        assert_eq!(proposed_branch("Fix login flow\nMore", None, false), "fix-login-flow");
        assert_eq!(proposed_branch("", None, true), "terminal");
        let issue = IssueRef {
            number: 42,
            url: "https://example.com/42".into(),
        };
        assert_eq!(
            proposed_branch("#42 Fix bug", Some(&issue), false),
            "issue-42-fix-bug"
        );
    }
}
