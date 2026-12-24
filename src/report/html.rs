//! Self-contained HTML report output.
//!
//! Renders a scan [`Report`](crate::pipeline::Report) as a single HTML
//! document with inline CSS and no external resources, so the file opens
//! offline with no network requests. Findings are grouped by severity.

use std::fmt::Write;

use super::{is_malicious, label, severity_of, AdvisorySeverities, Severity};
use crate::pipeline::Report;

const STYLE: &str = "\
body{font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;margin:2rem;color:#1f2328;background:#fff}
h1{font-size:1.5rem}
table{border-collapse:collapse;margin:1rem 0}
th,td{border:1px solid #d0d7de;padding:.35rem .6rem;text-align:left}
.severity{margin-top:1.5rem}
.badge{display:inline-block;padding:.1rem .5rem;border-radius:.6rem;color:#fff;font-size:.8rem;font-weight:600}
.critical{background:#82071e}
.high{background:#cf222e}
.medium{background:#bf8700}
.low{background:#0969da}
.finding{border:1px solid #d0d7de;border-radius:.4rem;padding:.75rem;margin:.75rem 0}
.meta{color:#57606a;font-size:.9rem}
code{background:#f6f8fa;padding:.05rem .25rem;border-radius:.25rem}
";

/// Escapes text for safe inclusion in HTML.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn severity_class(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "critical",
        Severity::High => "high",
        Severity::Medium => "medium",
        Severity::Low => "low",
    }
}

fn ecosystem_name(ecosystem: &crate::model::Ecosystem) -> &'static str {
    use crate::model::Ecosystem;
    match ecosystem {
        Ecosystem::Npm => "npm",
        Ecosystem::PyPI => "PyPI",
        Ecosystem::CratesIo => "crates.io",
        Ecosystem::Go => "Go",
        Ecosystem::Maven => "Maven",
        Ecosystem::RubyGems => "RubyGems",
        Ecosystem::Packagist => "Packagist",
    }
}

/// Renders `report` as a single self-contained HTML document.
pub fn render(report: &Report, advisories: &AdvisorySeverities) -> String {
    let mut out = String::new();
    // Writing to a String can't fail.
    let _ = write_report(&mut out, report, advisories);
    out
}

fn write_report(
    out: &mut String,
    report: &Report,
    advisories: &AdvisorySeverities,
) -> std::fmt::Result {
    writeln!(out, "<!DOCTYPE html>")?;
    writeln!(out, "<html lang=\"en\">")?;
    writeln!(out, "<head>")?;
    writeln!(out, "<meta charset=\"utf-8\">")?;
    writeln!(out, "<title>DepRadar Security Report</title>")?;
    writeln!(out, "<style>{STYLE}</style>")?;
    writeln!(out, "</head>")?;
    writeln!(out, "<body>")?;
    writeln!(out, "<h1>DepRadar Security Report</h1>")?;

    writeln!(out, "<h2>Summary</h2>")?;
    writeln!(out, "<table>")?;
    writeln!(out, "<tr><th>Metric</th><th>Count</th></tr>")?;
    writeln!(out, "<tr><td>Total Packages</td><td>{}</td></tr>", report.summary.packages)?;
    writeln!(out, "<tr><td>Typosquats</td><td>{}</td></tr>", report.summary.typosquats)?;
    writeln!(
        out,
        "<tr><td>Vulnerabilities</td><td>{}</td></tr>",
        report.summary.vulnerabilities
    )?;
    writeln!(out, "<tr><td>Suppressed</td><td>{}</td></tr>", report.summary.suppressed)?;
    writeln!(out, "<tr><td>Warnings</td><td>{}</td></tr>", report.summary.warnings)?;
    writeln!(out, "</table>")?;

    writeln!(out, "<h2>Findings</h2>")?;
    if report.findings.is_empty() {
        writeln!(out, "<p>No security issues found.</p>")?;
    } else {
        for severity in [
            Severity::Critical,
            Severity::High,
            Severity::Medium,
            Severity::Low,
        ] {
            let group: Vec<_> = report
                .findings
                .iter()
                .filter(|f| severity_of(f, advisories) == severity)
                .collect();
            if group.is_empty() {
                continue;
            }
            writeln!(out, "<section class=\"severity\">")?;
            writeln!(
                out,
                "<h3><span class=\"badge {}\">{}</span> ({})</h3>",
                severity_class(severity),
                label(severity).to_uppercase(),
                group.len()
            )?;
            for finding in group {
                writeln!(out, "<div class=\"finding\">")?;
                write!(
                    out,
                    "<div><strong><code>{}</code></strong>",
                    escape(&finding.package)
                )?;
                if let Some(version) = &finding.version {
                    write!(out, " @ <code>{}</code>", escape(version))?;
                }
                writeln!(out, "</div>")?;
                writeln!(
                    out,
                    "<div class=\"meta\">{} · {} · {}</div>",
                    ecosystem_name(&finding.ecosystem),
                    if finding.direct { "Direct" } else { "Transitive" },
                    if is_malicious(finding) {
                        "malicious package"
                    } else {
                        label(severity)
                    }
                )?;
                if !finding.path.is_empty() {
                    writeln!(
                        out,
                        "<div class=\"meta\">Path: {}</div>",
                        escape(&finding.path.join(" → "))
                    )?;
                }
                writeln!(out, "</div>")?;
            }
            writeln!(out, "</section>")?;
        }
    }

    if !report.suppressed.is_empty() {
        writeln!(out, "<h2>Suppressed Findings</h2>")?;
        writeln!(out, "<ul>")?;
        for suppressed in &report.suppressed {
            writeln!(
                out,
                "<li>{} — {}</li>",
                escape(&suppressed.finding),
                escape(&suppressed.reason)
            )?;
        }
        writeln!(out, "</ul>")?;
    }

    if !report.warnings.is_empty() {
        writeln!(out, "<h2>Warnings</h2>")?;
        writeln!(out, "<ul>")?;
        for warning in &report.warnings {
            writeln!(out, "<li>{}</li>", escape(warning))?;
        }
        writeln!(out, "</ul>")?;
    }

    writeln!(out, "</body>")?;
    writeln!(out, "</html>")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Ecosystem, Finding, FindingKind};
    use crate::pipeline::Report;

    fn sample_report() -> Report {
        let mut report = Report::default();
        report.summary.packages = 2;
        report.findings.push(Finding {
            package: "expresss".to_string(),
            version: Some("1.0.0".to_string()),
            ecosystem: Ecosystem::Npm,
            direct: true,
            path: Vec::new(),
            kind: FindingKind::Typosquat {
                distance_match: Some(("express".to_string(), 1)),
                homoglyph_match: None,
            },
        });
        report
    }

    #[test]
    fn renders_self_contained_html_grouped_by_severity() {
        let html = render(&sample_report(), &AdvisorySeverities::default());
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<style>"));
        assert!(html.contains("expresss"));
        assert!(html.contains("HIGH"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn escapes_html_in_package_names() {
        let mut report = Report::default();
        report.findings.push(Finding {
            package: "<script>alert(1)</script>".to_string(),
            version: None,
            ecosystem: Ecosystem::Npm,
            direct: true,
            path: Vec::new(),
            kind: FindingKind::Deprecated {
                replacement: None,
            },
        });
        let html = render(&report, &AdvisorySeverities::default());
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;"));
    }
}
