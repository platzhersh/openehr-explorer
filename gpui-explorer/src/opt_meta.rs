//! Metadata of an OPT, read from the `<description>` element (port of `OptMetadata.vue`, PRD-0008): authorship, contributors,
//! lifecycle state, purpose and the `other_details` entries (checksums, namespaces, semantic version …).
//! Pure and unit-tested; it works on the tokenizer the XML highlighter uses, so no XML crate is needed.

use crate::highlight::split_markup;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OptMeta {
    pub author_name: Option<String>,
    pub organisation: Option<String>,
    pub email: Option<String>,
    pub date: Option<String>,
    pub contributors: Vec<String>,
    pub lifecycle: Option<String>,
    pub purpose: Option<String>,
    /// `other_details` as (id, value), in document order.
    pub other: Vec<(String, String)>,
}

/// The spec's lifecycle vocabulary (`SPEC_LIFECYCLE_VALUES` in `template-lifecycle.ts`).
const SPEC_LIFECYCLE: [&str; 7] = [
    "unmanaged",
    "in_development",
    "release_candidate",
    "published",
    "superseded",
    "deprecated",
    "obsolete",
];

/// Whether a lifecycle value is outside the openEHR vocabulary (case-insensitive); OPTs from older tools ship e.g. `Initial`.
pub fn lifecycle_is_non_standard(value: &str) -> bool {
    let v = value.trim().to_lowercase();
    !v.is_empty() && !SPEC_LIFECYCLE.contains(&v.as_str())
}

fn tag_name(tag: &str) -> &str {
    let t = tag.trim_start_matches('<').trim_start_matches('/');
    t.split(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .next()
        .unwrap_or("")
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let rest = tag.split_once(char::is_whitespace)?.1;
    let mut s = rest;
    while let Some(eq) = s.find('=') {
        let key = s[..eq]
            .trim()
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or("");
        let after = s[eq + 1..].trim_start();
        let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let end = after[1..].find(quote)?;
        if key == name {
            return Some(unescape(&after[1..1 + end]));
        }
        s = &after[end + 2..];
    }
    None
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Tokens of the first `<description>` element (without its own tags); `None` when there is none or it is empty.
fn description_tokens(parts: &[(bool, String)]) -> Option<&[(bool, String)]> {
    let start = parts
        .iter()
        .position(|(t, s)| *t && !s.starts_with("</") && tag_name(s) == "description")?;
    let mut depth = 0usize;
    for (i, (is_tag, s)) in parts.iter().enumerate().skip(start) {
        if !*is_tag || tag_name(s) != "description" {
            continue;
        }
        if s.starts_with("</") {
            depth -= 1;
            if depth == 0 {
                return Some(&parts[start + 1..i]);
            }
        } else if !s.ends_with("/>") {
            depth += 1;
        }
    }
    None
}

/// `None` when the XML has no `<description>`.
pub fn parse(xml: &str) -> Option<OptMeta> {
    let parts = split_markup(xml);
    let d = description_tokens(&parts)?;
    let mut m = OptMeta::default();
    let mut i = 0;
    while i < d.len() {
        let (is_tag, tag) = &d[i];
        if !*is_tag || tag.starts_with("</") || tag.starts_with("<!") || tag.starts_with("<?") {
            i += 1;
            continue;
        }
        let name = tag_name(tag);
        // `<x>text</x>` -> Some(text); `<x/>` or `<x></x>` -> empty; a container with children -> None.
        let text = if tag.ends_with("/>") {
            Some(String::new())
        } else {
            match (d.get(i + 1), d.get(i + 2)) {
                (Some((false, t)), Some((true, c))) if c.starts_with("</") => Some(unescape(t)),
                (Some((true, c)), _) if c.starts_with("</") => Some(String::new()),
                _ => None,
            }
        };
        if let Some(text) = text {
            let value = text.trim().to_string();
            match name {
                "original_author" => {
                    if let (Some(id), false) = (attr(tag, "id"), value.is_empty()) {
                        match id.as_str() {
                            "name" => m.author_name = Some(value),
                            "organisation" => m.organisation = Some(value),
                            "email" => m.email = Some(value),
                            "date" => m.date = Some(value),
                            _ => {}
                        }
                    }
                }
                "other_contributors" => m.contributors.extend(
                    value
                        .split(',')
                        .map(|c| c.trim().to_string())
                        .filter(|c| !c.is_empty()),
                ),
                "lifecycle_state" => m.lifecycle = Some(value).filter(|v| !v.is_empty()),
                // `<purpose>` inside `<details>`; "Not Specified" is not meaningful.
                "purpose" if !value.is_empty() && !value.eq_ignore_ascii_case("not specified") => {
                    m.purpose = Some(value)
                }
                "other_details" => {
                    if let Some(id) = attr(tag, "id") {
                        m.other.push((id, value));
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    Some(m)
}

impl OptMeta {
    /// "Name (Organisation)", as the Vue panel shows the author.
    pub fn author(&self) -> Option<String> {
        let mut parts = Vec::new();
        parts.extend(self.author_name.clone());
        parts.extend(self.organisation.as_ref().map(|o| format!("({o})")));
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    fn detail(&self, key: &str) -> Option<&str> {
        self.other
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }

    /// The "Technical" rows in the Vue order (known keys first, then the remaining non-empty `other_details`).
    pub fn technical(&self) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = Vec::new();
        let mut push = |label: &str, v: Option<&str>| {
            if let Some(v) = v {
                rows.push((label.to_string(), v.to_string()));
            }
        };
        push("MD5-CAM-1.0.1", self.detail("MD5-CAM-1.0.1"));
        push("PARENT:MD5-CAM-1.0.1", self.detail("PARENT:MD5-CAM-1.0.1"));
        push("Semantic Version", self.detail("sem_ver"));
        push("Original Namespace", self.detail("original_namespace"));
        if self.detail("custodian_namespace") != self.detail("original_namespace") {
            push("Custodian Namespace", self.detail("custodian_namespace"));
        }
        push("Build UID", self.detail("build_uid"));
        push("Generated By", self.detail("Generated By"));
        const KNOWN: [&str; 10] = [
            "MD5-CAM-1.0.1",
            "PARENT:MD5-CAM-1.0.1",
            "sem_ver",
            "original_namespace",
            "custodian_namespace",
            "build_uid",
            "Generated By",
            "licence",
            "custodian_organisation",
            "original_publisher",
        ];
        for (k, v) in &self.other {
            if !KNOWN.contains(&k.as_str()) && !v.is_empty() {
                rows.push((k.clone(), v.clone()));
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPT: &str = r#"<?xml version="1.0"?><template xmlns="http://schemas.openehr.org/v1"><language><code_string>en</code_string></language>
<description>
  <original_author id="name">Hendrik Heiser</original_author>
  <original_author id="organisation">Cistec &amp; Co</original_author>
  <original_author id="email">h@example.org</original_author>
  <original_author id="date">2025-03-19</original_author>
  <other_contributors>Jonas Bucher (Reviewer), Ann Lee</other_contributors>
  <lifecycle_state>Initial</lifecycle_state>
  <other_details id="licence">CC-BY</other_details>
  <other_details id="MD5-CAM-1.0.1">0b1daab3</other_details>
  <other_details id="sem_ver">&gt;=1.1.0</other_details>
  <other_details id="original_namespace">com.cistec</other_details>
  <other_details id="custodian_namespace">com.cistec</other_details>
  <other_details id="empty"/>
  <other_details id="extra">kept</other_details>
  <details><language><code_string>en</code_string></language><purpose>Records vital signs</purpose><use>x</use></details>
</description>
<uid><value>u</value></uid><definition><description>not this one</description></definition></template>"#;

    #[test]
    fn reads_the_first_description() {
        let m = parse(OPT).unwrap();
        assert_eq!(m.author().as_deref(), Some("Hendrik Heiser (Cistec & Co)"));
        assert_eq!(
            (m.email.as_deref(), m.date.as_deref()),
            (Some("h@example.org"), Some("2025-03-19"))
        );
        assert_eq!(m.contributors, vec!["Jonas Bucher (Reviewer)", "Ann Lee"]);
        assert_eq!(m.lifecycle.as_deref(), Some("Initial"));
        assert_eq!(m.purpose.as_deref(), Some("Records vital signs"));
    }

    #[test]
    fn technical_rows_follow_the_vue_order_and_skip_noise() {
        let t = parse(OPT).unwrap().technical();
        let labels: Vec<&str> = t.iter().map(|(k, _)| k.as_str()).collect();
        // licence is known-but-not-technical, `empty` has no value, custodian == original is hidden.
        assert_eq!(
            labels,
            vec![
                "MD5-CAM-1.0.1",
                "Semantic Version",
                "Original Namespace",
                "extra"
            ]
        );
        assert_eq!(t[1].1, ">=1.1.0");
    }

    #[test]
    fn lifecycle_classification() {
        assert!(lifecycle_is_non_standard("Initial") && lifecycle_is_non_standard("AuthorDraft"));
        assert!(
            !lifecycle_is_non_standard("Published")
                && !lifecycle_is_non_standard("")
                && !lifecycle_is_non_standard("in_development")
        );
    }

    #[test]
    fn missing_or_placeholder_data() {
        assert_eq!(parse("<template><definition/></template>"), None);
        let m = parse("<template><description><details><purpose>Not Specified</purpose></details></description></template>").unwrap();
        assert_eq!(m, OptMeta::default());
        assert_eq!(
            attr(r#"<a x='1' id="q&amp;r" y=2>"#, "id").as_deref(),
            Some("q&r")
        );
        assert_eq!(attr("<a/>", "id"), None);
    }
}
