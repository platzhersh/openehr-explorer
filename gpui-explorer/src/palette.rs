//! The command palette (Ctrl/Cmd+K): the list of quick actions and the matcher that ranks them. A port of
//! `src/lib/commandPalette.ts` of the Tauri app (same scoring), free of GPUI so it is unit-tested. Tours, What's New and the update
//! check are not ported, so their commands are absent.
use crate::View;

/// What a command does once it has everything it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Goto(View),
    SearchEhrs,
    OpenEhr,
    OpenTemplate,
    NewComposition,
    RunSavedQuery,
    SwitchServer,
    AddServer,
    TestConnection,
    ToggleSidebar,
    ToggleInspector,
    ClearInspector,
    OpenDocs,
}

/// What the palette asks for before running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Run,
    /// A typed value (`optional`: an empty value is allowed).
    Prompt {
        label: &'static str,
        placeholder: &'static str,
        optional: bool,
    },
    /// One of a list built when the command is chosen.
    Pick {
        label: &'static str,
        placeholder: &'static str,
        empty: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub id: &'static str,
    pub label: &'static str,
    /// Extra words that find this command (e.g. "aql" for the AQL runner).
    pub keywords: &'static [&'static str],
    pub shortcut: Option<&'static str>,
    pub step: Step,
    pub run: Do,
}

/// One selectable entry of a `Pick` command's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
}

const fn cmd(
    id: &'static str,
    label: &'static str,
    keywords: &'static [&'static str],
    shortcut: Option<&'static str>,
    step: Step,
    run: Do,
) -> Command {
    Command {
        id,
        label,
        keywords,
        shortcut,
        step,
        run,
    }
}

const fn go(
    id: &'static str,
    label: &'static str,
    keywords: &'static [&'static str],
    view: View,
) -> Command {
    cmd(id, label, keywords, None, Step::Run, Do::Goto(view))
}

pub const COMMANDS: &[Command] = &[
    go(
        "go:dashboard",
        "Go to Dashboard",
        &["Dashboard", "dashboard", "home", "overview"],
        View::Dashboard,
    ),
    go(
        "go:ehrs",
        "Go to EHR Browser",
        &["EHR Browser", "ehrs"],
        View::Ehrs,
    ),
    go(
        "go:templates",
        "Go to Templates",
        &["Templates", "templates"],
        View::Templates,
    ),
    go(
        "go:aql",
        "Go to AQL Runner",
        &["AQL Runner", "aql"],
        View::Aql,
    ),
    go(
        "go:terminology",
        "Go to Terminology",
        &["Terminology", "terminology"],
        View::Terminology,
    ),
    go(
        "go:servers",
        "Go to Servers",
        &["Servers", "servers"],
        View::Servers,
    ),
    go(
        "go:settings",
        "Go to Settings",
        &["settings", "preferences", "options"],
        View::Settings,
    ),
    cmd(
        "ehr:search",
        "Search EHRs",
        &["find", "filter", "subject", "ehr"],
        None,
        Step::Prompt {
            label: "Search EHRs",
            placeholder: "EHR ID prefix or subject:ID, namespace:…, created-after:…",
            optional: true,
        },
        Do::SearchEhrs,
    ),
    cmd(
        "ehr:open",
        "Open EHR by ID",
        &["ehr", "id", "uuid", "goto"],
        None,
        Step::Prompt {
            label: "Open EHR",
            placeholder: "EHR ID (UUID)",
            optional: false,
        },
        Do::OpenEhr,
    ),
    cmd(
        "template:open",
        "Open template by ID",
        &["template", "opt", "web template"],
        None,
        Step::Prompt {
            label: "Open template",
            placeholder: "Template ID",
            optional: false,
        },
        Do::OpenTemplate,
    ),
    cmd(
        "composition:new",
        "New composition from template",
        &[
            "create",
            "add",
            "template",
            "compose",
            "form",
            "composition",
        ],
        None,
        Step::Pick {
            label: "New composition",
            placeholder: "Pick a template",
            empty: "No templates on this server",
        },
        Do::NewComposition,
    ),
    cmd(
        "query:run",
        "Run saved query",
        &["aql", "execute", "saved", "query"],
        None,
        Step::Pick {
            label: "Run saved query",
            placeholder: "Pick a saved query to run",
            empty: "No saved queries for this server",
        },
        Do::RunSavedQuery,
    ),
    cmd(
        "server:switch",
        "Switch server",
        &["server", "profile", "connection", "cdr", "change"],
        None,
        Step::Pick {
            label: "Switch server",
            placeholder: "Pick a server profile",
            empty: "No servers configured",
        },
        Do::SwitchServer,
    ),
    cmd(
        "server:add",
        "Add server",
        &[
            "server",
            "profile",
            "connection",
            "cdr",
            "new",
            "create",
            "connect",
        ],
        None,
        Step::Run,
        Do::AddServer,
    ),
    cmd(
        "server:test",
        "Test connection to active server",
        &["server", "connection", "ping", "check", "status", "health"],
        None,
        Step::Run,
        Do::TestConnection,
    ),
    cmd(
        "app:docs",
        "Open documentation",
        &["docs", "help", "manual", "guide"],
        Some("Ctrl+Shift+D"),
        Step::Run,
        Do::OpenDocs,
    ),
    cmd(
        "sidebar:toggle",
        "Toggle sidebar",
        &[
            "sidebar",
            "collapse",
            "expand",
            "minimize",
            "navigation",
            "icons",
            "hide",
            "show",
        ],
        Some("Ctrl+B"),
        Step::Run,
        Do::ToggleSidebar,
    ),
    cmd(
        "inspector:toggle",
        "Toggle Request Inspector",
        &[
            "inspector",
            "requests",
            "http",
            "log",
            "debug",
            "show",
            "hide",
        ],
        Some("Ctrl+Shift+I"),
        Step::Run,
        Do::ToggleInspector,
    ),
    cmd(
        "inspector:clear",
        "Clear Request Inspector history",
        &["inspector", "requests", "log", "history", "clear", "delete"],
        None,
        Step::Run,
        Do::ClearInspector,
    ),
];

/// Score `query` against `text`: higher is better, `None` means no match. Prefix and word-start matches beat plain substrings,
/// which beat subsequences.
pub fn score_text(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    if q.is_empty() {
        return Some(0);
    }
    if t == q {
        return Some(1000);
    }
    if t.starts_with(&q) {
        return Some(900 - t.len() as i32);
    }
    if let Some(p) = word_start(&t, &q) {
        return Some(700 - p as i32);
    }
    if let Some(i) = find(&t, &q, 0) {
        return Some(500 - i as i32);
    }
    subsequence(&t, &q)
}

fn find(t: &[char], q: &[char], from: usize) -> Option<usize> {
    (from..=t.len().checked_sub(q.len())?).find(|&i| t[i..i + q.len()] == *q)
}

/// The first place `q` occurs at the start of the text or right after a character that is not a letter or digit.
fn word_start(t: &[char], q: &[char]) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = find(t, q, from) {
        if i == 0 || !t[i - 1].is_ascii_alphanumeric() {
            return Some(i);
        }
        from = i + 1;
    }
    None
}

/// Every query char appears in order; tighter spans score higher.
fn subsequence(t: &[char], q: &[char]) -> Option<i32> {
    let (mut pos, mut first) = (0usize, None);
    for &ch in q {
        let at = t[pos..].iter().position(|&c| c == ch)? + pos;
        first.get_or_insert(at);
        pos = at + 1;
    }
    Some(200 - (pos as i32 - 1 - first? as i32))
}

fn score_command(query: &str, c: &Command) -> Option<i32> {
    // Every whitespace-separated word must match the label or a keyword; the label beats keyword hits.
    let mut total = 0;
    for word in query.split_whitespace() {
        let best = std::iter::once(c.label)
            .chain(c.keywords.iter().copied())
            .enumerate()
            .filter_map(|(i, text)| score_text(word, text).map(|s| if i == 0 { s } else { s - 50 }))
            .max()?;
        total += best;
    }
    Some(total)
}

/// Commands matching `query`, best first; all of them (in order) for an empty query.
pub fn filter_commands<'a>(query: &str, commands: &'a [Command]) -> Vec<&'a Command> {
    if query.trim().is_empty() {
        return commands.iter().collect();
    }
    let mut hits: Vec<(i32, usize, &Command)> = commands
        .iter()
        .enumerate()
        .filter_map(|(order, c)| score_command(query, c).map(|s| (s, order, c)))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|h| h.2).collect()
}

/// Choices matching `query` (by label or detail), best first; all, in order, for an empty query.
pub fn filter_choices<'a>(query: &str, choices: &'a [Choice]) -> Vec<&'a Choice> {
    if query.trim().is_empty() {
        return choices.iter().collect();
    }
    let mut hits: Vec<(i32, usize, &Choice)> = choices
        .iter()
        .enumerate()
        .filter_map(|(order, c)| {
            let mut total = 0;
            for word in query.split_whitespace() {
                let label = score_text(word, &c.label);
                let detail = score_text(word, c.detail.as_deref().unwrap_or("")).map(|d| d - 50);
                total += label.into_iter().chain(detail).max()?;
            }
            Some((total, order, c))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|h| h.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(q: &str) -> Vec<&'static str> {
        filter_commands(q, COMMANDS)
            .iter()
            .map(|c| c.label)
            .collect()
    }

    #[test]
    fn an_empty_query_lists_everything_in_order() {
        assert_eq!(labels("").len(), COMMANDS.len());
        assert_eq!(labels("  ")[0], "Go to Dashboard");
    }

    #[test]
    fn prefix_beats_word_start_beats_substring_beats_subsequence() {
        let s = |t| score_text("ab", t).unwrap();
        assert!(s("abc") > s("x ab") && s("x ab") > s("xab") && s("xab") > s("a-b"));
        assert_eq!(score_text("ab", "ab"), Some(1000));
        assert_eq!(score_text("zz", "abc"), None);
    }

    #[test]
    fn labels_and_keywords_both_find_a_command() {
        assert_eq!(labels("aql")[0], "Go to AQL Runner");
        assert!(labels("collapse").contains(&"Toggle sidebar"));
        assert!(labels("saved").contains(&"Run saved query"));
    }

    #[test]
    fn every_word_must_match() {
        assert!(labels("server test").contains(&"Test connection to active server"));
        assert!(!labels("server zzz").contains(&"Add server"));
        assert!(labels("zzzz").is_empty());
    }

    #[test]
    fn command_ids_are_unique() {
        let mut ids: Vec<_> = COMMANDS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), COMMANDS.len());
    }

    #[test]
    fn choices_match_label_or_detail() {
        let cs = vec![
            Choice {
                id: "1".into(),
                label: "Local".into(),
                detail: Some("http://localhost:8080".into()),
            },
            Choice {
                id: "2".into(),
                label: "Better".into(),
                detail: Some("https://better.example.org".into()),
            },
        ];
        assert_eq!(filter_choices("", &cs).len(), 2);
        assert_eq!(filter_choices("better", &cs)[0].id, "2");
        assert_eq!(filter_choices("localhost", &cs)[0].id, "1");
        assert!(filter_choices("nothing", &cs).is_empty());
    }
}
