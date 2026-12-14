use std::path::Path;
use std::sync::LazyLock;

use globset::Glob;
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{ArbitraError, Result};

static TRAIT_NAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9]+(?:-[a-z0-9]+)*$").expect("valid trait name regex"));

/// Optional model routing tier for a trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TraitTier {
    /// Evaluated directly by `[decision_model]`.
    Default,
    /// Atomic trait routed to `[fast_decision_model]` when configured (falls back to `[decision_model]`).
    Fast,
}

/// A reusable coding preference stored as `.agents/traits/<name>.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TraitDoc {
    /// Unique kebab-case trait name without a redundant `trait-` prefix (max 80 chars).
    pub name: String,
    /// What artifact, action, or pattern to identify and assess.
    pub subject: String,
    /// Authoritative, standalone criterion that should hold about the subject.
    pub requirement: String,
    /// Optional natural-language scope and exceptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applicability: Option<String>,
    /// Why this preference matters; explains intent without adding hidden rules.
    pub purpose: String,
    /// Optional path globs restricting which files this trait is evaluated against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// Optional routing tier (`fast` routes atomic traits to `[fast_decision_model]` when configured).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<TraitTier>,
    /// Optional supporting Markdown guidance, examples, diffs, or references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TraitFrontmatter {
    name: String,
    subject: String,
    requirement: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    applicability: Option<String>,
    purpose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paths: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tier: Option<TraitTier>,
}

impl TraitDoc {
    pub fn validate(&self) -> Result<()> {
        validate_trait_name(&self.name)?;
        if self.subject.trim().is_empty() {
            return Err(ArbitraError::Config(format!(
                "trait '{}' has empty subject",
                self.name
            )));
        }
        if self.requirement.trim().is_empty() {
            return Err(ArbitraError::Config(format!(
                "trait '{}' has empty requirement",
                self.name
            )));
        }
        if self.purpose.trim().is_empty() {
            return Err(ArbitraError::Config(format!(
                "trait '{}' has empty purpose",
                self.name
            )));
        }
        if let Some(app) = &self.applicability
            && app.trim().is_empty()
        {
            return Err(ArbitraError::Config(format!(
                "trait '{}' has blank applicability (omit when unused)",
                self.name
            )));
        }
        if let Some(paths) = &self.paths {
            for pattern in paths {
                if pattern.trim().is_empty() {
                    return Err(ArbitraError::Config(format!(
                        "trait '{}' contains an empty path glob",
                        self.name
                    )));
                }
                Glob::new(pattern)?;
            }
        }
        Ok(())
    }

    pub fn is_fast(&self) -> bool {
        self.tier == Some(TraitTier::Fast)
    }

    /// Normalize optional empty fields to `None`.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.name = self.name.trim().to_string();
        self.subject = self.subject.trim().to_string();
        self.requirement = self.requirement.trim().to_string();
        self.purpose = self.purpose.trim().to_string();
        self.applicability = self
            .applicability
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self.paths = self.paths.and_then(|mut list| {
            list.retain(|s| !s.trim().is_empty());
            (!list.is_empty()).then_some(list)
        });
        if self.tier == Some(TraitTier::Default) {
            self.tier = None;
        }
        self.context = self
            .context
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self
    }

    /// Compute a stable SHA-256 fingerprint of the semantic rule for evaluation caching.
    ///
    /// Excludes `tier` because model routing does not change the trait's semantics or prompt.
    pub fn fingerprint(&self) -> String {
        let mut semantic = self.clone();
        semantic.tier = None;
        let canonical = serde_json::to_vec(&semantic).unwrap_or_default();
        let digest = Sha256::digest(canonical);
        format!("sha256:{}", hex::encode(digest))
    }

    /// Serialize this trait as Markdown with YAML frontmatter.
    pub fn to_markdown(&self) -> Result<String> {
        self.validate()?;
        let fm = TraitFrontmatter {
            name: self.name.clone(),
            subject: self.subject.clone(),
            requirement: self.requirement.clone(),
            applicability: self.applicability.clone(),
            purpose: self.purpose.clone(),
            paths: self.paths.clone(),
            tier: self.tier.filter(|t| *t != TraitTier::Default),
        };
        let yaml = serde_yaml_ng::to_string(&fm).map_err(|err| {
            ArbitraError::Config(format!("failed to serialize trait YAML: {err}"))
        })?;
        let mut out = String::new();
        out.push_str("---\n");
        out.push_str(yaml.trim_end());
        out.push_str("\n---\n");
        if let Some(ctx) = &self.context {
            let trimmed = ctx.trim();
            if !trimmed.is_empty() {
                out.push_str(trimmed);
                out.push('\n');
            }
        }
        Ok(out)
    }
}

pub fn validate_trait_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 80
        || name.starts_with("trait-")
        || !TRAIT_NAME_RE.is_match(name)
    {
        return Err(ArbitraError::InvalidTraitName(name.to_string()));
    }
    Ok(())
}

/// Parse a Markdown document with YAML frontmatter into a validated [`TraitDoc`].
pub fn parse_trait_markdown(text: &str, path: &Path) -> Result<TraitDoc> {
    let normalized = text.replace("\r\n", "\n");
    let rest = normalized
        .strip_prefix("---\n")
        .ok_or_else(|| ArbitraError::TraitParse {
            path: path.to_path_buf(),
            message: "document must begin with YAML frontmatter delimiter '---'".to_string(),
        })?;

    let (yaml_part, body_part) = if let Some((fm, body)) = rest.split_once("\n---\n") {
        (fm, body)
    } else if let Some(fm) = rest.strip_suffix("\n---") {
        (fm, "")
    } else if let Some(fm) = rest.strip_suffix("\n---\n") {
        (fm, "")
    } else {
        return Err(ArbitraError::TraitParse {
            path: path.to_path_buf(),
            message: "missing closing YAML frontmatter delimiter '---'".to_string(),
        });
    };

    let fm: TraitFrontmatter =
        serde_yaml_ng::from_str(yaml_part).map_err(|err| ArbitraError::TraitParse {
            path: path.to_path_buf(),
            message: format!("invalid YAML frontmatter: {err}"),
        })?;

    let context = {
        let trimmed = body_part.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    };

    let doc = TraitDoc {
        name: fm.name,
        subject: fm.subject,
        requirement: fm.requirement,
        applicability: fm.applicability,
        purpose: fm.purpose,
        paths: fm.paths,
        tier: fm.tier.filter(|t| *t != TraitTier::Default),
        context,
    };

    doc.validate().map_err(|err| ArbitraError::TraitParse {
        path: path.to_path_buf(),
        message: err.to_string(),
    })?;

    // Ensure filename stem matches canonical trait name when the path has a stem.
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        && stem != doc.name
    {
        return Err(ArbitraError::TraitParse {
            path: path.to_path_buf(),
            message: format!(
                "filename stem '{stem}' does not match frontmatter name '{}'",
                doc.name
            ),
        });
    }

    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_trait_names() {
        assert!(validate_trait_name("direct-callbacks").is_ok());
        assert!(validate_trait_name("v5-root-zero-async").is_ok());
        assert!(validate_trait_name("trait-bad-prefix").is_err());
        assert!(validate_trait_name("UpperCase").is_err());
        assert!(validate_trait_name("has_underscore").is_err());
        assert!(validate_trait_name("").is_err());
        assert!(validate_trait_name(&"a".repeat(81)).is_err());
    }

    #[test]
    fn round_trips_markdown_frontmatter_and_context() {
        let doc = TraitDoc {
            name: "direct-callbacks".to_string(),
            subject: "Callbacks passed to higher-order functions.".to_string(),
            requirement: "Pass compatible functions directly instead of forwarding arrows."
                .to_string(),
            applicability: Some("TypeScript and JavaScript source files.".to_string()),
            purpose: "Expose callback behavior without redundant wrappers.".to_string(),
            paths: Some(vec!["src/**/*.ts".to_string()]),
            tier: Some(TraitTier::Fast),
            context: Some("```diff\n-items.map(x => parse(x))\n+items.map(parse)\n```".to_string()),
        };

        let md = doc.to_markdown().unwrap();
        assert!(md.contains("tier: fast"));
        let parsed = parse_trait_markdown(&md, Path::new("direct-callbacks.md")).unwrap();
        assert_eq!(parsed, doc);
        assert!(parsed.is_fast());

        let mut without_tier = doc.clone();
        without_tier.tier = None;
        assert_eq!(doc.fingerprint(), without_tier.fingerprint());
    }

    #[test]
    fn rejects_mismatched_filename_stem() {
        let md = "---\nname: one-name\nsubject: s\nrequirement: r\npurpose: p\n---\n";
        let err = parse_trait_markdown(md, Path::new("other-name.md")).unwrap_err();
        assert!(matches!(err, ArbitraError::TraitParse { .. }));
    }
}
