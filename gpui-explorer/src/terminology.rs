//! The Terminology browser's FHIR operations (`CodeSystem/$lookup`, `ValueSet/$expand`, `$validate-code`, `CodeSystem/$subsumes`):
//! openEHR terminology names to FHIR system URIs, the request URLs, and the response parsers. Port of the Tauri
//! `commands/terminology.rs` (same URL shapes and error text); pure and unit-tested. The GPUI glue is in `terminology_view.rs`.

use serde_json::Value;

/// FHIR CodeSystem URI of an openEHR `TERMINOLOGY_ID`. Matching ignores a `(version)` suffix, case and `-`/`_`/space separators, so
/// `SNOMED-CT(2003)`, `snomed_ct` and `SNOMED CT` all resolve; `LNC…` is LOINC whatever its version suffix.
pub fn fhir_system(terminology: &str) -> Option<&'static str> {
    let unversioned = terminology.split('(').next().unwrap_or(terminology);
    let key: String = unversioned
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if let Some(rest) = key.strip_prefix("LNC") {
        if rest.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return Some("http://loinc.org");
        }
    }
    Some(match key.as_str() {
        "SNOMEDCT" | "SNOMED" | "SCT" => "http://snomed.info/sct",
        "LOINC" => "http://loinc.org",
        "ICD10" => "http://hl7.org/fhir/sid/icd-10",
        "ICD9CM" => "http://hl7.org/fhir/sid/icd-9-cm",
        "ICD10CM" => "http://hl7.org/fhir/sid/icd-10-cm",
        "ICD11" => "http://id.who.int/icd/release/11/mms",
        "ICPC2" => "http://hl7.org/fhir/sid/icpc-2",
        "RXNORM" => "http://www.nlm.nih.gov/research/umls/rxnorm",
        "ATC" => "http://www.whocc.no/atc",
        "UCUM" => "http://unitsofmeasure.org",
        "ISO31661" => "urn:iso:std:iso:3166",
        "ISO6391" => "urn:ietf:bcp:47",
        "IANAMEDIATYPES" => "urn:ietf:bcp:13",
        _ => return None,
    })
}

/// The system actually queried: the mapped FHIR URI, or what was typed (a URI already, or an unknown name the server will reject).
pub fn system_for(typed: &str) -> String {
    let typed = typed.trim();
    fhir_system(typed).map_or_else(|| typed.to_string(), String::from)
}

fn enc(s: &str) -> String {
    crate::net::urlencode(s)
}

fn base(url: &str) -> &str {
    url.trim_end_matches('/')
}

pub fn lookup_url(server: &str, system: &str, code: &str) -> String {
    format!(
        "{}/CodeSystem/$lookup?system={}&code={}",
        base(server),
        enc(system),
        enc(code)
    )
}

pub fn expand_url(server: &str, value_set: &str, filter: &str, count: u32) -> String {
    let mut url = format!("{}/ValueSet/$expand?url={}", base(server), enc(value_set));
    if !filter.is_empty() {
        url.push_str(&format!("&filter={}", enc(filter)));
    }
    url.push_str(&format!("&count={count}"));
    url
}

/// Membership in a value set when one is given, otherwise plain validity in the code system.
pub fn validate_url(server: &str, system: &str, code: &str, value_set: &str) -> String {
    if value_set.is_empty() {
        format!(
            "{}/CodeSystem/$validate-code?url={}&code={}",
            base(server),
            enc(system),
            enc(code)
        )
    } else {
        format!(
            "{}/ValueSet/$validate-code?url={}&system={}&code={}",
            base(server),
            enc(value_set),
            enc(system),
            enc(code)
        )
    }
}

pub fn subsumes_url(server: &str, system: &str, code_a: &str, code_b: &str) -> String {
    format!(
        "{}/CodeSystem/$subsumes?system={}&codeA={}&codeB={}",
        base(server),
        enc(system),
        enc(code_a),
        enc(code_b)
    )
}

/// Error text for a non-success answer; names the system / value set that was actually requested.
pub fn http_error(status: u16, requested: &str, body: &str) -> String {
    let snippet: String = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(300)
        .collect();
    format!("Terminology server returned HTTP {status} for `{requested}`: {snippet}")
}

/// A named scalar of a FHIR `Parameters` resource: string, then code, then boolean.
fn param<'a>(params: &'a [Value], name: &str) -> Option<&'a Value> {
    params
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(name))
}

fn scalar(p: &Value) -> Option<String> {
    p.get("valueString")
        .or_else(|| p.get("valueCode"))
        .and_then(Value::as_str)
        .map(String::from)
        .or_else(|| {
            p.get("valueBoolean")
                .and_then(Value::as_bool)
                .map(|b| b.to_string())
        })
}

fn parameters(body: &str, what: &str) -> Result<Vec<Value>, String> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| format!("Failed to parse {what} response: {e}"))?;
    Ok(v.get("parameter")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

#[derive(Clone, Debug, PartialEq)]
pub struct CodeDescription {
    pub system: String,
    pub code: String,
    pub display: Option<String>,
    pub designations: Vec<String>,
    pub properties: Vec<(String, String)>,
}

pub fn parse_description(body: &str, system: &str, code: &str) -> Result<CodeDescription, String> {
    let params = parameters(body, "$lookup")?;
    let part = |p: &Value, name: &str| {
        p.get("part")
            .and_then(Value::as_array)
            .and_then(|parts| param(parts, name))
            .and_then(scalar)
    };
    let mut d = CodeDescription {
        system: system.into(),
        code: code.into(),
        display: param(&params, "display").and_then(scalar),
        designations: vec![],
        properties: vec![],
    };
    for p in &params {
        match p.get("name").and_then(Value::as_str) {
            Some("designation") => d.designations.extend(part(p, "value")),
            Some("property") => {
                if let (Some(c), Some(v)) = (part(p, "code"), part(p, "value")) {
                    d.properties.push((c, v));
                }
            }
            _ => {}
        }
    }
    Ok(d)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Concept {
    pub system: Option<String>,
    pub code: Option<String>,
    pub display: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expansion {
    pub total: Option<i64>,
    pub concepts: Vec<Concept>,
}

pub fn parse_expansion(body: &str) -> Result<Expansion, String> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| format!("Failed to parse $expand response: {e}"))?;
    let Some(exp) = v.get("expansion") else {
        return Ok(Expansion {
            total: Some(0),
            concepts: vec![],
        });
    };
    let text = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).map(String::from);
    Ok(Expansion {
        total: exp.get("total").and_then(Value::as_i64),
        concepts: exp
            .get("contains")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|c| Concept {
                        system: text(c, "system"),
                        code: text(c, "code"),
                        display: text(c, "display"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Validation {
    pub result: bool,
    pub message: Option<String>,
    pub display: Option<String>,
}

pub fn parse_validation(body: &str) -> Result<Validation, String> {
    let params = parameters(body, "$validate-code")?;
    Ok(Validation {
        result: param(&params, "result")
            .and_then(|p| p.get("valueBoolean"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        message: param(&params, "message").and_then(scalar),
        display: param(&params, "display").and_then(scalar),
    })
}

/// `equivalent` / `subsumes` / `subsumed-by` / `not-subsumed` (or `unknown` when the server says nothing).
pub fn parse_subsumption(body: &str) -> Result<String, String> {
    let params = parameters(body, "$subsumes")?;
    Ok(param(&params, "outcome")
        .and_then(scalar)
        .unwrap_or_else(|| "unknown".into()))
}

pub fn explain_subsumption(outcome: &str) -> &'static str {
    match outcome {
        "equivalent" => "Code A and Code B are the same concept.",
        "subsumes" => "Code A is a broader concept that includes Code B.",
        "subsumed-by" => "Code A is a narrower concept, included in Code B.",
        "not-subsumed" => "Neither code subsumes the other.",
        _ => "The server gave no recognised outcome.",
    }
}

/// Well-known FHIR core value sets, one click each on the Expand tab.
pub const EXPAND_PRESETS: [(&str, &str); 4] = [
    (
        "Administrative Gender",
        "http://hl7.org/fhir/ValueSet/administrative-gender",
    ),
    (
        "Marital Status",
        "http://hl7.org/fhir/ValueSet/marital-status",
    ),
    (
        "Observation Status",
        "http://hl7.org/fhir/ValueSet/observation-status",
    ),
    (
        "Condition Clinical Status",
        "http://hl7.org/fhir/ValueSet/condition-clinical",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_openehr_names_to_fhir_systems() {
        assert_eq!(fhir_system("SNOMED-CT"), Some("http://snomed.info/sct"));
        for alias in ["SNOMED-CT(2003)", "SNOMED_CT", "snomed ct", "SNOMEDCT"] {
            assert_eq!(
                fhir_system(alias),
                Some("http://snomed.info/sct"),
                "{alias}"
            );
        }
        for alias in ["LNC", "LNC205", "lnc2.71", "LNC205(2.05)", "loinc"] {
            assert_eq!(fhir_system(alias), Some("http://loinc.org"), "{alias}");
        }
        assert_eq!(fhir_system("LNCX"), None);
        assert_eq!(fhir_system("UCUM"), Some("http://unitsofmeasure.org"));
        assert_eq!(fhir_system("made-up"), None);
    }

    #[test]
    fn an_unknown_system_is_sent_as_typed() {
        assert_eq!(system_for(" SNOMED-CT "), "http://snomed.info/sct");
        assert_eq!(system_for("http://example.org/cs"), "http://example.org/cs");
    }

    #[test]
    fn builds_the_operation_urls() {
        let s = "http://tx.example/fhir/";
        assert_eq!(lookup_url(s, "http://snomed.info/sct", "91302008"), "http://tx.example/fhir/CodeSystem/$lookup?system=http%3A%2F%2Fsnomed.info%2Fsct&code=91302008");
        assert_eq!(
            expand_url(s, "http://v/s", "", 100),
            "http://tx.example/fhir/ValueSet/$expand?url=http%3A%2F%2Fv%2Fs&count=100"
        );
        assert!(expand_url(s, "u", "a b", 20).ends_with("&filter=a%20b&count=20"));
        assert_eq!(
            subsumes_url(s, "sys", "A", "B"),
            "http://tx.example/fhir/CodeSystem/$subsumes?system=sys&codeA=A&codeB=B"
        );
    }

    #[test]
    fn validate_targets_the_value_set_or_the_code_system() {
        assert_eq!(
            validate_url("http://t", "http://s", "c", ""),
            "http://t/CodeSystem/$validate-code?url=http%3A%2F%2Fs&code=c"
        );
        assert_eq!(
            validate_url("http://t", "http://s", "c", "http://vs"),
            "http://t/ValueSet/$validate-code?url=http%3A%2F%2Fvs&system=http%3A%2F%2Fs&code=c"
        );
    }

    #[test]
    fn parses_a_lookup_with_designations_and_properties() {
        let body = r#"{"resourceType":"Parameters","parameter":[{"name":"display","valueString":"Hypertension"},
            {"name":"designation","part":[{"name":"language","valueCode":"en"},{"name":"value","valueString":"High blood pressure"}]},
            {"name":"property","part":[{"name":"code","valueCode":"parent"},{"name":"value","valueCode":"38341003"}]},
            {"name":"property","part":[{"name":"code","valueCode":"inactive"},{"name":"value","valueBoolean":false}]},
            {"name":"property","part":[{"name":"code","valueCode":"incomplete"}]}]}"#;
        let d = parse_description(body, "sys", "c").unwrap();
        assert_eq!(d.display.as_deref(), Some("Hypertension"));
        assert_eq!(d.designations, vec!["High blood pressure"]);
        assert_eq!(
            d.properties,
            vec![
                ("parent".to_string(), "38341003".to_string()),
                ("inactive".to_string(), "false".to_string())
            ]
        );
        assert!(parse_description("not json", "s", "c").is_err());
    }

    #[test]
    fn parses_an_expansion_and_an_empty_one() {
        let body = r#"{"expansion":{"total":2,"contains":[{"system":"s","code":"male","display":"Male"},{"code":"female"}]}}"#;
        let e = parse_expansion(body).unwrap();
        assert_eq!(e.total, Some(2));
        assert_eq!(
            e.concepts[0],
            Concept {
                system: Some("s".into()),
                code: Some("male".into()),
                display: Some("Male".into())
            }
        );
        assert_eq!(e.concepts[1].display, None);
        assert_eq!(
            parse_expansion("{}").unwrap(),
            Expansion {
                total: Some(0),
                concepts: vec![]
            }
        );
    }

    #[test]
    fn parses_validation_and_subsumption() {
        let v = parse_validation(r#"{"parameter":[{"name":"result","valueBoolean":true},{"name":"display","valueString":"Male"}]}"#).unwrap();
        assert_eq!(
            v,
            Validation {
                result: true,
                message: None,
                display: Some("Male".into())
            }
        );
        assert!(
            !parse_validation(r#"{"parameter":[{"name":"message","valueString":"bad"}]}"#)
                .unwrap()
                .result
        );
        assert_eq!(
            parse_subsumption(r#"{"parameter":[{"name":"outcome","valueCode":"subsumes"}]}"#)
                .unwrap(),
            "subsumes"
        );
        assert_eq!(parse_subsumption("{}").unwrap(), "unknown");
        assert!(explain_subsumption("subsumed-by").contains("narrower"));
    }

    #[test]
    fn http_errors_name_what_was_requested() {
        assert_eq!(
            http_error(404, "http://s", "no\n  such  system"),
            "Terminology server returned HTTP 404 for `http://s`: no such system"
        );
    }
}
