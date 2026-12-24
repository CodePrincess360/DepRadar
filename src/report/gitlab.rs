//! [GitLab Code Quality](https://docs.gitlab.com/ee/ci/testing/code_quality.html)
//! report output: a JSON array of issues GitLab renders in merge requests.
//!
//! Each finding becomes one issue with a stable `fingerprint`, a `severity`
//! (`critical`, `major`, `minor`, `info`), a `location` pointing at the
//! scanned lockfile and the line naming the package, and a `description`.

use serde_json::{json, Value};

use super::{is_malicious, label, severity_of, AdvisorySeverities, Severity};
use crate::model::{Finding, FindingKind};
use crate::pipeline::Report;

/// GitLab's severity bucket for a DepRadar severity.
fn severity(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "critical",
        Severity::High => "major",
        Severity::Medium => "minor",
        Severity::Low => "info",
    }
}

/// The rule id for a finding kind, matching the SARIF rule ids.
fn check_name(kind: &FindingKind) -> &'static str {
    match kind {
        FindingKind::Typosquat { .. } => "typosquat",
        FindingKind::Vulnerability { .. } => "vulnerability",
        FindingKind::NonRegistrySource { .. } => "non-registry-source",
        FindingKind::Deprecated { .. } => "deprecated",
        FindingKind::License { .. } => "license",
    }
}

/// Renders `report` as a GitLab Code Quality report. `lockfile` is the
/// scanned file's contents, used to point each issue at the line naming its
/// package; without it issues point at line 1.
pub fn to_gitlab(report: &Report, advisories: &AdvisorySeverities, lockfile: Option<&str>) -> Value {
    let path = report.path.to_string_lossy().replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path).to_string();
    let issues: Vec<Value> = report
        .findings
        .iter()
        .map(|finding| issue(finding, advisories, &path, lockfile))
        .collect();
    Value::Array(issues)
}

fn issue(
    finding: &Finding,
    advisories: &AdvisorySeverities,
    path: &str,
    lockfile: Option<&str>,
) -> Value {
    let severity = severity_of(finding, advisories);
    let line = lockfile
        .and_then(|contents| line_of(contents, &finding.package))
        .unwrap_or(1);
    let advisory = match &finding.kind {
        FindingKind::Vulnerability { advisory_id, .. } => advisory_id.as_str(),
        _ => "",
    };
    let fingerprint = format!(
        "{}:{}:{}@{}:{advisory}",
        check_name(&finding.kind),
        finding.ecosystem.as_osv_str(),
        finding.package,
        finding.version.as_deref().unwrap_or("")
    );
    let mut description = format!("[{}] {finding}", label(severity));
    if is_malicious(finding) {
        description.push_str(" (malicious package)");
    }

    json!({
        "description": description,
        "check_name": check_name(&finding.kind),
        "fingerprint": fingerprint,
        "severity": severity(severity),
        "location": {
            "path": path,
            "lines": { "begin": line },
        },
    })
}

/// 1-based number of the first line in `contents` that names `package`.
fn line_of(contents: &str, package: &str) -> Option<usize> {
    let quoted = format!("\"{package}\"");
    contents.lines().position(|line| {
        line.contains(&quoted)
            || line.contains(&format!("node_modules/{package}"))
            || line.trim_start().starts_with(package)
    }).map(|index| index + 1)
}
