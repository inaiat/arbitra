use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::cache::{Classification, Evidence};
use crate::engine::evaluate::{CheckReport, CheckStatus};

pub fn render_html(report: &CheckReport, project_root: &Path) -> String {
    let summary = &report.summary;
    let canon_root = fs::canonicalize(project_root).unwrap_or_else(|_| project_root.to_path_buf());
    let project_name = canon_root
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("project");

    let total_findings = report.total_findings();
    let violations = summary.violations;
    let inconclusive = summary.inconclusive;

    // Aggregate per-trait counts: (violations, inconclusive)
    let mut trait_counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for file in &report.files {
        for chunk in &file.chunks {
            for finding in &chunk.findings {
                let entry = trait_counts
                    .entry(finding.trait_name.as_str())
                    .or_insert((0, 0));
                if finding.assessment.classification == Classification::Violation {
                    entry.0 += 1;
                } else {
                    entry.1 += 1;
                }
            }
        }
    }
    let mut sorted_traits: Vec<(&str, usize, usize)> = trait_counts
        .into_iter()
        .map(|(name, (v, i))| (name, v, i))
        .collect();
    sorted_traits.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)).then_with(|| a.0.cmp(b.0)));

    let (status_class, status_label) = match summary.status {
        CheckStatus::Clean => ("status-clean", "Clean".to_owned()),
        CheckStatus::Findings if violations > 0 => {
            ("status-violation", format!("{violations} violation(s)"))
        }
        CheckStatus::Findings => (
            "status-inconclusive",
            format!("{inconclusive} inconclusive"),
        ),
        CheckStatus::NoTraits => ("status-muted", "No traits".to_owned()),
        CheckStatus::NoFiles => ("status-muted", "No files".to_owned()),
        CheckStatus::NoEligibleFiles if summary.pending_assessments > 0 => (
            "status-inconclusive",
            format!("{} pending", summary.pending_assessments),
        ),
        CheckStatus::NoEligibleFiles => ("status-muted", "No eligible files".to_owned()),
    };

    let mut out = String::with_capacity(16 * 1024);
    let _ = write!(
        out,
        r#"<!DOCTYPE html>
<html lang="en" data-theme="dark">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Arbitra Report — {project_name_esc}</title>
<style>
:root, [data-theme="dark"] {{
  --bg: #0c0b0a;
  --surface: #151311;
  --surface-2: #1d1a17;
  --border: #2a2520;
  --border-strong: #3a332c;
  --text: #f5f2ed;
  --muted: #a69d94;
  --amber: #f59e0b;
  --amber-soft: rgba(245, 158, 11, 0.14);
  --red: #f87171;
  --red-soft: rgba(248, 113, 113, 0.14);
  --green: #34d399;
  --green-soft: rgba(52, 211, 153, 0.14);
  --code-bg: #0f0d0b;
  --shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
}}
[data-theme="light"] {{
  --bg: #faf8f5;
  --surface: #ffffff;
  --surface-2: #f4f0ea;
  --border: #e5dfd6;
  --border-strong: #d3c9bc;
  --text: #1a1714;
  --muted: #665d54;
  --amber: #b45309;
  --amber-soft: rgba(217, 119, 6, 0.12);
  --red: #dc2626;
  --red-soft: rgba(220, 38, 38, 0.10);
  --green: #059669;
  --green-soft: rgba(5, 150, 105, 0.10);
  --code-bg: #f6f3ee;
  --shadow: 0 4px 16px rgba(26, 23, 20, 0.06);
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", Roboto, sans-serif;
  line-height: 1.55;
  -webkit-font-smoothing: antialiased;
}}
code, pre, .mono {{
  font-family: ui-monospace, SFMono-Regular, "JetBrains Mono", Menlo, Monaco, Consolas, monospace;
}}
.wrap {{
  max-width: 1180px;
  margin: 0 auto;
  padding: 28px 20px 64px;
}}
header {{
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--border);
}}
.brand {{
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}}
.brand-mark {{
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-weight: 800;
  letter-spacing: 0.06em;
  font-size: 13px;
  color: var(--amber);
  background: var(--amber-soft);
  border: 1px solid rgba(245, 158, 11, 0.35);
  padding: 4px 10px;
  border-radius: 999px;
}}
.brand h1 {{
  margin: 0;
  font-size: 20px;
  font-weight: 700;
  letter-spacing: -0.01em;
}}
.version {{
  font-size: 12px;
  color: var(--muted);
}}
.status-pill {{
  font-size: 12px;
  font-weight: 600;
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid transparent;
}}
.status-clean {{ color: var(--green); background: var(--green-soft); border-color: rgba(52,211,153,0.3); }}
.status-violation {{ color: var(--red); background: var(--red-soft); border-color: rgba(248,113,113,0.3); }}
.status-inconclusive {{ color: var(--amber); background: var(--amber-soft); border-color: rgba(245,158,11,0.3); }}
.status-muted {{ color: var(--muted); background: var(--surface-2); border-color: var(--border); }}
.header-controls {{
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}}
.control-group {{
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}}
select, .btn {{
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  padding: 6px 10px;
  font-size: 12px;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}}
select:hover, .btn:hover {{
  border-color: var(--amber);
  background: var(--surface-2);
}}
.kpis {{
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
  gap: 12px;
  margin: 22px 0;
}}
.kpi {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 14px 16px;
  box-shadow: var(--shadow);
}}
.kpi-label {{
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--muted);
}}
.kpi-val {{
  font-size: 26px;
  font-weight: 700;
  margin-top: 4px;
  line-height: 1.15;
}}
.kpi-sub {{
  font-size: 12px;
  color: var(--muted);
  margin-top: 4px;
}}
.kpi-red .kpi-val {{ color: var(--red); }}
.kpi-amber .kpi-val {{ color: var(--amber); }}
.kpi-green .kpi-val {{ color: var(--green); }}
.banner {{
  background: var(--amber-soft);
  border: 1px solid rgba(245, 158, 11, 0.35);
  color: var(--text);
  border-radius: 10px;
  padding: 12px 16px;
  font-size: 13px;
  margin-bottom: 18px;
}}
.banner-clean {{
  background: var(--green-soft);
  border-color: rgba(52, 211, 153, 0.35);
  text-align: center;
  padding: 36px 20px;
  font-size: 16px;
  font-weight: 600;
}}
.toolbar {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 14px 16px;
  margin-bottom: 18px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}}
.toolbar-row {{
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  justify-content: space-between;
}}
.tabs {{
  display: inline-flex;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 3px;
  gap: 3px;
}}
.tab {{
  background: transparent;
  color: var(--muted);
  border: none;
  border-radius: 6px;
  padding: 5px 11px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}}
.tab.active {{
  background: var(--amber);
  color: #0c0b0a;
}}
.search {{
  flex: 1;
  min-width: 220px;
  max-width: 420px;
  background: var(--code-bg);
  color: var(--text);
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  padding: 7px 12px;
  font-size: 13px;
}}
.search:focus {{
  outline: none;
  border-color: var(--amber);
}}
.trait-chips {{
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}}
.chip {{
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  background: var(--surface-2);
  color: var(--text);
  border: 1px solid var(--border);
  border-radius: 999px;
  padding: 4px 10px;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}}
.chip:hover {{ border-color: var(--amber); }}
.chip.active {{
  background: var(--amber-soft);
  border-color: var(--amber);
  color: var(--amber);
}}
.chip-count {{
  font-size: 11px;
  color: var(--muted);
  font-weight: 600;
}}
.results-meta {{
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
  font-size: 12px;
  color: var(--muted);
  margin-bottom: 12px;
}}
details.traits-drawer {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 12px 16px;
  margin-bottom: 18px;
}}
details.traits-drawer summary {{
  cursor: pointer;
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
}}
.traits-grid {{
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
  gap: 10px;
  margin-top: 12px;
}}
.trait-ref {{
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 12px;
  font-size: 12px;
}}
.trait-ref h3 {{
  margin: 0 0 4px;
  font-size: 13px;
  color: var(--amber);
}}
.trait-ref p {{
  margin: 4px 0 0;
  color: var(--muted);
}}
.file-card {{
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  margin-bottom: 14px;
  overflow: hidden;
  box-shadow: var(--shadow);
}}
.file-card.hidden, .finding.hidden {{ display: none; }}
.file-header {{
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 16px;
  background: var(--surface-2);
  border-bottom: 1px solid var(--border);
  cursor: pointer;
  user-select: none;
}}
.file-card.collapsed .file-header {{ border-bottom: none; }}
.file-card.collapsed .file-body {{ display: none; }}
.file-path {{
  font-size: 13px;
  font-weight: 600;
  overflow-wrap: anywhere;
}}
.file-badges {{
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}}
.badge {{
  font-size: 11px;
  font-weight: 700;
  padding: 2px 8px;
  border-radius: 999px;
  letter-spacing: 0.03em;
}}
.badge-violation {{ color: var(--red); background: var(--red-soft); }}
.badge-inconclusive {{ color: var(--amber); background: var(--amber-soft); }}
.finding {{
  padding: 14px 16px;
  border-bottom: 1px solid var(--border);
}}
.finding:last-child {{ border-bottom: none; }}
.finding-top {{
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}}
.loc-link {{
  color: var(--amber);
  text-decoration: none;
  font-size: 13px;
  font-weight: 600;
  overflow-wrap: anywhere;
}}
.loc-link:hover {{ text-decoration: underline; }}
.loc-meta {{
  font-size: 12px;
  color: var(--muted);
}}
.copy-btn {{
  background: transparent;
  color: var(--muted);
  border: 1px solid var(--border);
  border-radius: 6px;
  padding: 2px 7px;
  font-size: 11px;
  cursor: pointer;
}}
.copy-btn:hover {{
  color: var(--text);
  border-color: var(--amber);
}}
.trait-pill {{
  font-size: 11px;
  background: var(--surface-2);
  color: var(--text);
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  padding: 2px 8px;
  cursor: pointer;
}}
.trait-pill:hover {{ border-color: var(--amber); color: var(--amber); }}
.rationale {{
  margin: 0 0 8px;
  font-size: 13.5px;
  color: var(--text);
}}
.quote {{
  margin: 8px 0;
  padding: 10px 12px;
  background: var(--code-bg);
  border: 1px solid var(--border);
  border-left: 3px solid var(--amber);
  border-radius: 8px;
  font-size: 12.5px;
  overflow-x: auto;
  white-space: pre-wrap;
  word-break: break-word;
}}
.suggestion {{
  margin-top: 8px;
  padding: 9px 12px;
  background: var(--green-soft);
  border: 1px solid rgba(52, 211, 153, 0.28);
  border-radius: 8px;
  font-size: 13px;
}}
.suggestion strong {{
  color: var(--green);
}}
.empty-filter {{
  display: none;
  text-align: center;
  padding: 36px 20px;
  color: var(--muted);
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
}}
footer {{
  margin-top: 32px;
  text-align: center;
  font-size: 12px;
  color: var(--muted);
}}
</style>
</head>
<body>
<div class="wrap">
<header>
  <div class="brand">
    <span class="brand-mark">ARBITRA</span>
    <h1>{project_name_esc}</h1>
    <span class="status-pill {status_class}">{status_label_esc}</span>
    <span class="version mono">v{version}</span>
  </div>
  <div class="header-controls">
    <label class="control-group">
      Open links in
      <select id="editor-scheme" aria-label="Editor link scheme">
        <option value="vscode">VS Code</option>
        <option value="zed">Zed</option>
        <option value="cursor">Cursor</option>
        <option value="file">File URL</option>
      </select>
    </label>
    <button type="button" class="btn" id="theme-toggle">Light theme</button>
  </div>
</header>

<section class="kpis">
  <div class="kpi kpi-red">
    <div class="kpi-label">Violations</div>
    <div class="kpi-val">{violations}</div>
    <div class="kpi-sub">across {finding_files} file(s)</div>
  </div>
  <div class="kpi kpi-amber">
    <div class="kpi-label">Inconclusive</div>
    <div class="kpi-val">{inconclusive}</div>
    <div class="kpi-sub">{total_findings} total finding(s)</div>
  </div>
  <div class="kpi">
    <div class="kpi-label">Checked Files</div>
    <div class="kpi-val">{checked_files}</div>
    <div class="kpi-sub">of {selected_files} selected</div>
  </div>
  <div class="kpi">
    <div class="kpi-label">Traits</div>
    <div class="kpi-val">{checked_traits}</div>
    <div class="kpi-sub">of {selected_traits} active</div>
  </div>
  <div class="kpi">
    <div class="kpi-label">Assessments</div>
    <div class="kpi-val">{assessments}</div>
    <div class="kpi-sub">{cache_hits} cached · {model_calls} model call(s)</div>
  </div>
  <div class="kpi">
    <div class="kpi-label">Elapsed</div>
    <div class="kpi-val">{elapsed_fmt}</div>
    <div class="kpi-sub">{pending_sub}</div>
  </div>
</section>
"#,
        project_name_esc = escape_html(project_name),
        status_label_esc = escape_html(&status_label),
        version = env!("CARGO_PKG_VERSION"),
        finding_files = report.files.len(),
        checked_files = summary.checked_files,
        selected_files = summary.selected_files,
        checked_traits = summary.checked_traits,
        selected_traits = summary.selected_traits,
        assessments = summary.assessments,
        cache_hits = summary.cache_hits,
        model_calls = summary.model_calls,
        elapsed_fmt = format_elapsed(summary.elapsed_ms),
        pending_sub = if summary.pending_assessments > 0 {
            format!("{} pending (uncached)", summary.pending_assessments)
        } else {
            "100% covered".to_owned()
        },
    );

    if summary.pending_assessments > 0 {
        let _ = writeln!(
            out,
            r#"<div class="banner">Partial cached report: <strong>{}</strong> assessment(s) are not yet cached. Run <code>arbitra check</code> to complete the remaining evaluations.</div>"#,
            summary.pending_assessments
        );
    }

    if total_findings == 0 {
        let empty_msg = match summary.status {
            CheckStatus::NoTraits => {
                "No checks ran — no traits were selected. Check trait directories and filters."
            }
            CheckStatus::NoFiles => {
                "No checks ran — no files matched the selection. Check paths and exclusions."
            }
            CheckStatus::NoEligibleFiles if summary.pending_assessments > 0 => {
                "No cached assessments found yet. Run 'arbitra check' first."
            }
            CheckStatus::NoEligibleFiles => {
                "No checks ran — all files were empty, binary, or outside the selected traits' scope."
            }
            CheckStatus::Clean | CheckStatus::Findings => "All clear — no findings detected.",
        };
        let banner_cls = if summary.status == CheckStatus::Clean {
            "banner banner-clean"
        } else {
            "banner"
        };
        let _ = writeln!(
            out,
            r#"<div class="{banner_cls}">{}</div>"#,
            escape_html(empty_msg)
        );
    } else {
        // Toolbar with severity tabs, search box, and trait chips
        let _ = write!(
            out,
            r#"<section class="toolbar">
  <div class="toolbar-row">
    <div class="tabs" role="tablist">
      <button type="button" class="tab active" data-severity="all">All ({total_findings})</button>
      <button type="button" class="tab" data-severity="violation">Violations ({violations})</button>
      <button type="button" class="tab" data-severity="inconclusive">Inconclusive ({inconclusive})</button>
    </div>
    <input type="search" id="search-input" class="search" placeholder="Filter by file, trait, rationale, code, or suggestion...">
    <div class="header-controls">
      <button type="button" class="btn" id="expand-all">Expand all</button>
      <button type="button" class="btn" id="collapse-all">Collapse all</button>
      <button type="button" class="btn" id="reset-filters">Reset</button>
    </div>
  </div>
  <div class="trait-chips" id="trait-chips">
"#
        );
        for (name, v, i) in &sorted_traits {
            let name_esc = escape_html(name);
            let total = v + i;
            let _ = writeln!(
                out,
                r#"    <button type="button" class="chip mono" data-trait="{name_esc}">{name_esc} <span class="chip-count">{total}</span></button>"#
            );
        }
        let _ = writeln!(out, "  </div>\n</section>");

        if !report.traits.is_empty() {
            let _ = writeln!(
                out,
                r#"<details class="traits-drawer">
  <summary>Referenced traits ({})</summary>
  <div class="traits-grid">"#,
                report.traits.len()
            );
            for t in &report.traits {
                let _ = writeln!(
                    out,
                    r#"    <div class="trait-ref">
      <h3 class="mono">{}</h3>
      <p><strong>Subject:</strong> {}</p>
      <p><strong>Requirement:</strong> {}</p>
      <p><strong>Purpose:</strong> {}</p>
    </div>"#,
                    escape_html(&t.name),
                    escape_html(&t.subject),
                    escape_html(&t.requirement),
                    escape_html(&t.purpose),
                );
            }
            let _ = writeln!(out, "  </div>\n</details>");
        }

        let _ = writeln!(
            out,
            r#"<div class="results-meta">
  <span id="visible-count">Showing {total_findings} of {total_findings} finding(s) across {} file(s)</span>
</div>
<main id="findings-list">"#,
            report.files.len()
        );

        for file in &report.files {
            let abs_path = Path::new(&file.path);
            let display_path = abs_path
                .strip_prefix(&canon_root)
                .or_else(|_| abs_path.strip_prefix(project_root))
                .map_or_else(|_| file.path.clone(), |p| p.display().to_string());
            let encoded_abs = encode_url_path(&file.path);

            let mut file_violations = 0usize;
            let mut file_inconclusive = 0usize;
            let mut file_findings: Vec<(
                &crate::engine::evaluate::ChunkReport,
                &crate::engine::evaluate::Finding,
                usize,
            )> = Vec::new();
            for chunk in &file.chunks {
                for finding in &chunk.findings {
                    if finding.assessment.classification == Classification::Violation {
                        file_violations += 1;
                    } else {
                        file_inconclusive += 1;
                    }
                    let line_num = match &finding.assessment.evidence {
                        Evidence::Verified { start_line, .. } => *start_line,
                        _ => chunk.review_start,
                    };
                    file_findings.push((chunk, finding, line_num));
                }
            }
            file_findings.sort_by(|a, b| {
                a.2.cmp(&b.2)
                    .then_with(|| {
                        let a_v = a.1.assessment.classification != Classification::Violation;
                        let b_v = b.1.assessment.classification != Classification::Violation;
                        a_v.cmp(&b_v)
                    })
                    .then_with(|| a.1.trait_name.cmp(&b.1.trait_name))
            });

            let display_esc = escape_html(&display_path);
            let _ = write!(
                out,
                r#"  <section class="file-card" data-file="{display_esc}">
    <div class="file-header">
      <span class="file-path mono">{display_esc}</span>
      <span class="file-badges">"#
            );
            if file_violations > 0 {
                let _ = write!(
                    out,
                    r#"<span class="badge badge-violation">{file_violations} violation</span>"#
                );
            }
            if file_inconclusive > 0 {
                let _ = write!(
                    out,
                    r#"<span class="badge badge-inconclusive">{file_inconclusive} inconclusive</span>"#
                );
            }
            let _ = writeln!(out, "</span>\n    </div>\n    <div class=\"file-body\">");

            for (chunk, finding, _) in file_findings {
                let (sev_key, sev_label, badge_cls, prob) = match finding.assessment.classification
                {
                    Classification::Violation => (
                        "violation",
                        "VIOLATION",
                        "badge-violation",
                        finding.assessment.probabilities.violation,
                    ),
                    Classification::Inconclusive => (
                        "inconclusive",
                        "INCONCLUSIVE",
                        "badge-inconclusive",
                        finding.assessment.probabilities.inconclusive,
                    ),
                    Classification::Compliant => (
                        "compliant",
                        "COMPLIANT",
                        "badge-inconclusive",
                        finding.assessment.probabilities.compliant,
                    ),
                    Classification::NotApplicable => (
                        "not-applicable",
                        "NOT-APPLICABLE",
                        "badge-inconclusive",
                        finding.assessment.probabilities.not_applicable,
                    ),
                };

                let (line_num, loc_meta, quote_opt) = match &finding.assessment.evidence {
                    Evidence::Verified {
                        start_line,
                        end_line,
                        quote,
                    } if start_line == end_line => {
                        (*start_line, String::new(), Some(quote.as_str()))
                    }
                    Evidence::Verified {
                        start_line,
                        end_line,
                        quote,
                    } => (
                        *start_line,
                        format!("(lines {start_line}–{end_line})"),
                        Some(quote.as_str()),
                    ),
                    Evidence::Ambiguous => (
                        chunk.review_start,
                        "(chunk, repeated quote)".to_owned(),
                        None,
                    ),
                    Evidence::Unmatched => (
                        chunk.review_start,
                        "(chunk, quote not found)".to_owned(),
                        None,
                    ),
                    Evidence::Unavailable => {
                        (chunk.review_start, "(chunk, no quote)".to_owned(), None)
                    }
                };

                let path_line = format!("{display_path}:{line_num}");
                let path_line_esc = escape_html(&path_line);
                let trait_esc = escape_html(&finding.trait_name);
                let default_href = format!("vscode://file{encoded_abs}:{line_num}");
                let mut search_blob = format!("{path_line} {} ", finding.trait_name);
                if let Some(r) = &finding.assessment.rationale {
                    search_blob.push_str(r);
                    search_blob.push(' ');
                }
                if let Some(q) = quote_opt {
                    search_blob.push_str(q);
                    search_blob.push(' ');
                }
                if let Some(s) = &finding.assessment.suggestion {
                    search_blob.push_str(s);
                }
                let search_esc = escape_html(&search_blob.to_lowercase());

                let _ = write!(
                    out,
                    r#"      <article class="finding" data-severity="{sev_key}" data-trait="{trait_esc}" data-search="{search_esc}">
        <div class="finding-top">
          <a class="loc-link mono" href="{default_href}" data-abs-path="{encoded_abs}" data-line="{line_num}">{path_line_esc}</a>"#
                );
                if !loc_meta.is_empty() {
                    let _ = write!(
                        out,
                        r#" <span class="loc-meta mono">{}</span>"#,
                        escape_html(&loc_meta)
                    );
                }
                let _ = writeln!(
                    out,
                    r#" <button type="button" class="copy-btn mono" data-copy="{path_line_esc}">Copy</button>
          <span class="badge {badge_cls}">{sev_label} {:.0}%</span>
          <button type="button" class="trait-pill mono" data-trait-jump="{trait_esc}">{trait_esc}</button>
        </div>"#,
                    prob * 100.0
                );

                if let Some(rationale) = &finding.assessment.rationale {
                    let _ = writeln!(
                        out,
                        r#"        <p class="rationale">{}</p>"#,
                        escape_html(rationale)
                    );
                }
                if let Some(quote) = quote_opt {
                    let _ = writeln!(
                        out,
                        r#"        <pre class="quote"><code>{}</code></pre>"#,
                        escape_html(quote)
                    );
                }
                if let Some(suggestion) = &finding.assessment.suggestion {
                    let _ = writeln!(
                        out,
                        r#"        <div class="suggestion"><strong>Suggested change:</strong> {}</div>"#,
                        escape_html(suggestion)
                    );
                }
                let _ = writeln!(out, "      </article>");
            }
            let _ = writeln!(out, "    </div>\n  </section>");
        }
        let _ = writeln!(
            out,
            r#"</main>
<div class="empty-filter" id="empty-filter">No findings match the current filters.</div>"#
        );
    }

    let _ = writeln!(
        out,
        r"<footer>Generated by Arbitra v{} — offline self-contained report</footer>
</div>
<script>
(() => {{
  const root = document.documentElement;
  const themeBtn = document.getElementById('theme-toggle');
  const applyTheme = (t) => {{
    root.setAttribute('data-theme', t);
    if (themeBtn) themeBtn.textContent = t === 'dark' ? 'Light theme' : 'Dark theme';
  }};
  try {{
    const savedTheme = localStorage.getItem('arbitra-report-theme');
    if (savedTheme === 'light' || savedTheme === 'dark') applyTheme(savedTheme);
  }} catch {{}}
  themeBtn?.addEventListener('click', () => {{
    const next = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
    applyTheme(next);
    try {{ localStorage.setItem('arbitra-report-theme', next); }} catch {{}}
  }});

  const schemeSelect = document.getElementById('editor-scheme');
  const buildHref = (scheme, absPath, line) => {{
    if (scheme === 'file') return `file://${{absPath}}#L${{line}}`;
    return `${{scheme}}://file${{absPath}}:${{line}}`;
  }};
  const applyScheme = (scheme) => {{
    document.querySelectorAll('a.loc-link').forEach((a) => {{
      const p = a.getAttribute('data-abs-path') || '';
      const l = a.getAttribute('data-line') || '1';
      a.setAttribute('href', buildHref(scheme, p, l));
    }});
  }};
  try {{
    const savedScheme = localStorage.getItem('arbitra-report-editor');
    if (savedScheme && schemeSelect) {{
      schemeSelect.value = savedScheme;
      applyScheme(savedScheme);
    }}
  }} catch {{}}
  schemeSelect?.addEventListener('change', (e) => {{
    const val = e.target.value;
    applyScheme(val);
    try {{ localStorage.setItem('arbitra-report-editor', val); }} catch {{}}
  }});

  document.querySelectorAll('.copy-btn').forEach((btn) => {{
    btn.addEventListener('click', async () => {{
      const text = btn.getAttribute('data-copy') || '';
      try {{
        await navigator.clipboard.writeText(text);
        const orig = btn.textContent;
        btn.textContent = 'Copied';
        setTimeout(() => {{ btn.textContent = orig; }}, 1200);
      }} catch {{}}
    }});
  }});

  document.querySelectorAll('.file-header').forEach((hdr) => {{
    hdr.addEventListener('click', () => hdr.parentElement?.classList.toggle('collapsed'));
  }});
  document.getElementById('expand-all')?.addEventListener('click', () => {{
    document.querySelectorAll('.file-card').forEach((c) => c.classList.remove('collapsed'));
  }});
  document.getElementById('collapse-all')?.addEventListener('click', () => {{
    document.querySelectorAll('.file-card').forEach((c) => c.classList.add('collapsed'));
  }});

  let activeSeverity = 'all';
  let activeTrait = '';
  const searchInput = document.getElementById('search-input');
  const cards = Array.from(document.querySelectorAll('.file-card'));
  const totalFindings = document.querySelectorAll('.finding').length;
  const countEl = document.getElementById('visible-count');
  const emptyEl = document.getElementById('empty-filter');

  const applyFilters = () => {{
    const q = (searchInput?.value || '').trim().toLowerCase();
    let visibleFindings = 0;
    let visibleFiles = 0;
    for (const card of cards) {{
      let cardVisible = 0;
      for (const f of card.querySelectorAll('.finding')) {{
        const sevOk = activeSeverity === 'all' || f.getAttribute('data-severity') === activeSeverity;
        const traitOk = !activeTrait || f.getAttribute('data-trait') === activeTrait;
        const textOk = !q || (f.getAttribute('data-search') || '').includes(q);
        const show = sevOk && traitOk && textOk;
        f.classList.toggle('hidden', !show);
        if (show) cardVisible++;
      }}
      card.classList.toggle('hidden', cardVisible === 0);
      if (cardVisible > 0) {{
        visibleFiles++;
        visibleFindings += cardVisible;
      }}
    }}
    if (countEl) {{
      countEl.textContent = `Showing ${{visibleFindings}} of ${{totalFindings}} finding(s) across ${{visibleFiles}} file(s)`;
    }}
    if (emptyEl) {{
      emptyEl.style.display = visibleFindings === 0 && totalFindings > 0 ? 'block' : 'none';
    }}
    document.querySelectorAll('#trait-chips .chip').forEach((c) => {{
      c.classList.toggle('active', c.getAttribute('data-trait') === activeTrait);
    }});
  }};

  document.querySelectorAll('.tab').forEach((tab) => {{
    tab.addEventListener('click', () => {{
      document.querySelectorAll('.tab').forEach((t) => t.classList.remove('active'));
      tab.classList.add('active');
      activeSeverity = tab.getAttribute('data-severity') || 'all';
      applyFilters();
    }});
  }});

  const toggleTrait = (trait) => {{
    activeTrait = activeTrait === trait ? '' : trait;
    applyFilters();
  }};
  document.querySelectorAll('#trait-chips .chip').forEach((chip) => {{
    chip.addEventListener('click', () => toggleTrait(chip.getAttribute('data-trait') || ''));
  }});
  document.querySelectorAll('.trait-pill').forEach((pill) => {{
    pill.addEventListener('click', () => toggleTrait(pill.getAttribute('data-trait-jump') || ''));
  }});
  searchInput?.addEventListener('input', applyFilters);
  document.getElementById('reset-filters')?.addEventListener('click', () => {{
    activeSeverity = 'all';
    activeTrait = '';
    if (searchInput) searchInput.value = '';
    document.querySelectorAll('.tab').forEach((t) => {{
      t.classList.toggle('active', t.getAttribute('data-severity') === 'all');
    }});
    applyFilters();
  }});
}})();
</script>
</body>
</html>",
        env!("CARGO_PKG_VERSION")
    );
    out
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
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

fn encode_url_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let prefixed = if normalized.starts_with('/') {
        normalized
    } else {
        format!("/{normalized}")
    };
    let mut out = String::with_capacity(prefixed.len());
    for b in prefixed.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' | b':' | b'~' => {
                out.push(char::from(b));
            }
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn format_elapsed(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        let secs = ms / 1000;
        let tenths = (ms % 1000) / 100;
        if secs >= 60 {
            format!("{}m{:02}s", secs / 60, secs % 60)
        } else {
            format!("{secs}.{tenths}s")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::{Assessment, Probabilities};
    use crate::engine::evaluate::{CheckSummary, ChunkReport, FileReport, Finding};
    use crate::trait_doc::TraitDoc;

    #[test]
    fn renders_escaped_findings_with_clickable_path_line_links() {
        let root = Path::new("/tmp/my-repo");
        let report = CheckReport {
            summary: CheckSummary {
                status: CheckStatus::Findings,
                selected_files: 10,
                selected_traits: 1,
                checked_files: 5,
                checked_traits: 1,
                assessments: 5,
                cache_hits: 5,
                pending_assessments: 2,
                model_calls: 0,
                elapsed_ms: 420,
                violations: 1,
                inconclusive: 0,
            },
            traits: vec![TraitDoc {
                name: "no-raw-html".into(),
                subject: "HTML escaping".into(),
                requirement: "Escape <script> tags.".into(),
                applicability: None,
                purpose: "Prevent XSS.".into(),
                paths: None,
                tier: None,
                context: None,
            }],
            files: vec![FileReport {
                path: "/tmp/my-repo/src/app.ts".into(),
                revision: "sha256:abc".into(),
                chunks: vec![ChunkReport {
                    start_line: 1,
                    review_start: 1,
                    review_end: 50,
                    text: String::new(),
                    findings: vec![Finding {
                        trait_name: "no-raw-html".into(),
                        assessment: Assessment {
                            classification: Classification::Violation,
                            probabilities: Probabilities {
                                compliant: 0.01,
                                violation: 0.99,
                                not_applicable: 0.0,
                                inconclusive: 0.0,
                            },
                            rationale: Some("Unescaped <script> tag.".into()),
                            evidence: Evidence::Verified {
                                quote: "el.innerHTML = `<script>${x}</script>`".into(),
                                start_line: 42,
                                end_line: 42,
                            },
                            additional_evidence: Vec::new(),
                            suggestion: Some("Use textContent instead.".into()),
                        },
                    }],
                }],
            }],
        };

        let html = render_html(&report, root);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("src/app.ts:42"));
        assert!(html.contains("vscode://file/tmp/my-repo/src/app.ts:42"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>${x}</script>"));
        assert!(html.contains("Partial cached report: <strong>2</strong>"));
    }

    #[test]
    fn renders_clean_report_state() {
        let report = CheckReport {
            summary: CheckSummary {
                status: CheckStatus::Clean,
                selected_files: 3,
                selected_traits: 2,
                checked_files: 3,
                checked_traits: 2,
                assessments: 6,
                cache_hits: 6,
                ..CheckSummary::default()
            },
            traits: Vec::new(),
            files: Vec::new(),
        };
        let html = render_html(&report, Path::new("/tmp/clean-repo"));
        assert!(html.contains("All clear — no findings detected."));
        assert!(html.contains("status-clean"));
    }
}
