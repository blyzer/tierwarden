//! `tw-sync validate`: is a candidate omp `models.yml` safe to put in place of the current one?
//!
//! The candidate fails (exit 4) when it does not parse, names fewer providers or fewer models than
//! the current file, drops a provider the current file has, or breaks a model reference in omp's
//! `config.yml` (`modelRoles`, `retry.fallbackChains`) that resolved against the current file.
//! The per-provider model diff is always reported. Only names and counts are printed, never a
//! value: these files hold API keys.
//!
//! A model "resolves" when its provider is defined in `models.yml` and lists the id in `models[].id`
//! or as a `modelOverrides` key. References to providers `models.yml` does not define (omp
//! built-ins such as `anthropic/...`) cannot be checked here and are counted as external; models
//! of discovery providers that have no override are unresolvable from the file on both sides.
//! Neither of those fails the check: only a reference that resolved before and no longer does.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use clap::Args;
use serde_yaml::Value;

use crate::{Failure, failure};

/// Exit code when the candidate does not validate.
pub const EXIT_INVALID: u8 = 4;

#[derive(Args)]
pub struct ValidateArgs {
    /// The `models.yml` in use now.
    #[arg(long, value_name = "FILE")]
    before: PathBuf,
    /// The candidate that would replace it.
    #[arg(long, value_name = "FILE")]
    after: PathBuf,
    /// omp's `config.yml`: its `modelRoles` and `retry.fallbackChains` must keep resolving.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
}

pub fn run(args: &ValidateArgs) -> Result<(), Failure> {
    let read =
        |p: &PathBuf| fs::read_to_string(p).map_err(|e| failure(format!("{}: {e}", p.display())));
    let config = args.config.as_ref().map(read).transpose()?;
    let report =
        validate(&read(&args.before)?, &read(&args.after)?, config.as_deref()).map_err(failure)?;
    print!("{}", report.render());
    report.into_result()
}

/// Model ids per provider name.
pub type Roster = BTreeMap<String, BTreeSet<String>>;

/// The providers of a `models.yml` and the model ids each one names.
pub fn roster(text: &str, what: &str) -> Result<Roster, String> {
    let doc: Value =
        serde_yaml::from_str(text).map_err(|e| format!("{what}: not valid YAML: {e}"))?;
    let mut out = Roster::new();
    let Some(providers) = doc.get("providers") else {
        return Ok(out);
    };
    let providers = providers
        .as_mapping()
        .ok_or_else(|| format!("{what}: `providers` is not a mapping"))?;
    for (name, p) in providers {
        let name = name
            .as_str()
            .ok_or_else(|| format!("{what}: a provider name is not a string"))?;
        let mut ids = BTreeSet::new();
        if let Some(models) = p.get("models").and_then(Value::as_sequence) {
            ids.extend(
                models
                    .iter()
                    .filter_map(|m| m.get("id").and_then(Value::as_str))
                    .map(str::to_owned),
            );
        }
        if let Some(o) = p.get("modelOverrides").and_then(Value::as_mapping) {
            ids.extend(o.keys().filter_map(Value::as_str).map(str::to_owned));
        }
        out.insert(name.to_owned(), ids);
    }
    Ok(out)
}

/// Every model reference in omp's `config.yml`: `(where, provider/model)`, first place each
/// reference appears.
pub fn references(config: &str) -> Result<Vec<(String, String)>, String> {
    let doc: Value =
        serde_yaml::from_str(config).map_err(|e| format!("config.yml: not valid YAML: {e}"))?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut push = |at: String, r: &str| {
        if seen.insert(r.to_owned()) {
            out.push((at, r.to_owned()));
        }
    };
    if let Some(roles) = doc.get("modelRoles").and_then(Value::as_mapping) {
        for (role, model) in roles {
            if let (Some(role), Some(model)) = (role.as_str(), model.as_str()) {
                push(format!("modelRoles.{role}"), model);
            }
        }
    }
    if let Some(chains) = doc
        .get("retry")
        .and_then(|r| r.get("fallbackChains"))
        .and_then(Value::as_mapping)
    {
        for (head, chain) in chains {
            let Some(head) = head.as_str() else { continue };
            if head != "default" {
                push(format!("retry.fallbackChains.{head}"), head);
            }
            for (i, m) in chain.as_sequence().into_iter().flatten().enumerate() {
                if let Some(m) = m.as_str() {
                    push(format!("retry.fallbackChains.{head}[{i}]"), m);
                }
            }
        }
    }
    Ok(out)
}

fn resolves(roster: &Roster, reference: &str) -> bool {
    reference
        .split_once('/')
        .is_some_and(|(p, id)| roster.get(p).is_some_and(|ids| ids.contains(id)))
}

#[derive(Debug, PartialEq, Eq)]
pub struct ProviderDiff {
    pub provider: String,
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, Default)]
pub struct Report {
    pub before_providers: usize,
    pub before_models: usize,
    pub after_providers: usize,
    pub after_models: usize,
    pub providers: Vec<ProviderDiff>,
    /// References in `config.yml` (0 without one).
    pub references: usize,
    /// ... whose provider `models.yml` defines (before or after).
    pub checked: usize,
    /// ... of those, resolving on both sides.
    pub resolved: usize,
    /// ... of those, not resolving before either (not a regression).
    pub unresolved_before: usize,
    /// `(where, reference)` that resolved before and no longer does.
    pub broken: Vec<(String, String)>,
    /// Every reason the candidate fails; empty when it validates.
    pub problems: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }

    pub fn into_result(self) -> Result<(), Failure> {
        if self.ok() {
            Ok(())
        } else {
            Err(Failure {
                code: EXIT_INVALID,
                message: format!(
                    "candidate models.yml does not validate: {}",
                    self.problems.join("; ")
                ),
            })
        }
    }

    pub fn render(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "validate: providers {} -> {}, models {} -> {}",
            self.before_providers, self.after_providers, self.before_models, self.after_models
        );
        let width = self
            .providers
            .iter()
            .map(|p| p.provider.len())
            .max()
            .unwrap_or(0);
        let n = |c: Option<usize>| c.map_or_else(|| "-".to_owned(), |c| c.to_string());
        for p in &self.providers {
            let change = if p.added == 0 && p.removed == 0 {
                "no change".to_owned()
            } else {
                format!("+{} -{}", p.added, p.removed)
            };
            let _ = writeln!(
                s,
                "  {:<width$}  {:>5} -> {:<5}  {change}",
                p.provider,
                n(p.before),
                n(p.after)
            );
        }
        let _ = writeln!(
            s,
            "  references: {} in config.yml, {} checked against models.yml ({} resolve, {} did not resolve before either), {} external",
            self.references,
            self.checked,
            self.resolved,
            self.unresolved_before,
            self.references - self.checked
        );
        for (at, r) in &self.broken {
            let _ = writeln!(s, "  BROKEN {at}: {r}");
        }
        if self.ok() {
            s.push_str("  result: OK\n");
        } else {
            for p in &self.problems {
                let _ = writeln!(s, "  FAIL {p}");
            }
        }
        s
    }
}

/// Compares the candidate `after` with the current `before`, checking `config` references.
/// `Err` only when `before` or `config` cannot be read as YAML (nothing to compare against); a
/// candidate that does not parse is a failed validation, not an error.
pub fn validate(before: &str, after: &str, config: Option<&str>) -> Result<Report, String> {
    let old = roster(before, "current models.yml")?;
    let refs = config.map(references).transpose()?.unwrap_or_default();
    let mut report = Report {
        before_providers: old.len(),
        before_models: old.values().map(BTreeSet::len).sum(),
        references: refs.len(),
        ..Report::default()
    };
    let new = match roster(after, "candidate models.yml") {
        Ok(r) => r,
        Err(e) => {
            report.problems.push(e);
            return Ok(report);
        }
    };
    report.after_providers = new.len();
    report.after_models = new.values().map(BTreeSet::len).sum();
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for name in names {
        let (b, a) = (old.get(name), new.get(name));
        let empty = BTreeSet::new();
        let (bs, as_) = (b.unwrap_or(&empty), a.unwrap_or(&empty));
        report.providers.push(ProviderDiff {
            provider: name.clone(),
            before: b.map(BTreeSet::len),
            after: a.map(BTreeSet::len),
            added: as_.difference(bs).count(),
            removed: bs.difference(as_).count(),
        });
    }
    let gone: Vec<&str> = old
        .keys()
        .filter(|p| !new.contains_key(*p))
        .map(String::as_str)
        .collect();
    if !gone.is_empty() {
        report
            .problems
            .push(format!("provider(s) gone: {}", gone.join(", ")));
    }
    if report.after_providers < report.before_providers {
        report.problems.push(format!(
            "fewer providers ({} < {})",
            report.after_providers, report.before_providers
        ));
    }
    if report.after_models < report.before_models {
        report.problems.push(format!(
            "fewer models ({} < {})",
            report.after_models, report.before_models
        ));
    }
    for (at, r) in refs {
        let managed = r
            .split_once('/')
            .is_some_and(|(p, _)| old.contains_key(p) || new.contains_key(p));
        if !managed {
            continue;
        }
        report.checked += 1;
        match (resolves(&old, &r), resolves(&new, &r)) {
            (true, true) => report.resolved += 1,
            (true, false) => report.broken.push((at, r)),
            (false, true) => report.resolved += 1,
            (false, false) => report.unresolved_before += 1,
        }
    }
    if !report.broken.is_empty() {
        report.problems.push(format!(
            "{} config.yml reference(s) no longer resolve",
            report.broken.len()
        ));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "\
providers:
  gw:
    apiKey: sk-secret-before
    modelOverrides:
      a: {}
      b: {}
  local:
    models:
      - id: m1
      - id: m2
";

    const CONFIG: &str = "\
modelRoles:
  default: gw/a
  smol: anthropic/claude
  free: gw/never
retry:
  fallbackChains:
    gw/a: [local/m1, gw/b, openai/x]
    default: [local/m2]
";

    #[test]
    fn an_unchanged_file_validates_and_counts_every_reference_once() {
        let r = validate(BEFORE, BEFORE, Some(CONFIG)).unwrap();
        assert!(r.ok(), "{:?}", r.problems);
        assert_eq!((r.before_providers, r.before_models), (2, 4));
        assert_eq!((r.after_providers, r.after_models), (2, 4));
        // gw/a, anthropic/claude, gw/never, local/m1, gw/b, openai/x, local/m2
        assert_eq!(r.references, 7);
        assert_eq!((r.checked, r.resolved, r.unresolved_before), (5, 4, 1));
        assert!(r.providers.iter().all(|p| p.added == 0 && p.removed == 0));
    }

    #[test]
    fn added_models_validate_and_show_in_the_per_provider_diff() {
        let after = BEFORE.replace("      b: {}\n", "      b: {}\n      c: {}\n");
        let r = validate(BEFORE, &after, Some(CONFIG)).unwrap();
        assert!(r.ok(), "{:?}", r.problems);
        let gw = r.providers.iter().find(|p| p.provider == "gw").unwrap();
        assert_eq!(
            (gw.before, gw.after, gw.added, gw.removed),
            (Some(2), Some(3), 1, 0)
        );
        assert!(r.render().contains("+1 -0"));
    }

    #[test]
    fn a_vanished_provider_fails() {
        let after = "providers:\n  gw:\n    modelOverrides:\n      a: {}\n      b: {}\n      c: {}\n      d: {}\n      e: {}\n";
        let r = validate(BEFORE, after, None).unwrap();
        assert!(!r.ok());
        assert!(
            r.problems.iter().any(|p| p == "provider(s) gone: local"),
            "{:?}",
            r.problems
        );
    }

    #[test]
    fn a_reference_that_stops_resolving_fails_even_when_the_count_holds() {
        // b is swapped for z: same counts, but the chain gw/a -> gw/b breaks.
        let after = BEFORE.replace("      b: {}\n", "      z: {}\n");
        let r = validate(BEFORE, &after, Some(CONFIG)).unwrap();
        assert!(!r.ok());
        assert_eq!(
            r.broken,
            vec![("retry.fallbackChains.gw/a[1]".to_owned(), "gw/b".to_owned())]
        );
        assert!(
            r.render()
                .contains("BROKEN retry.fallbackChains.gw/a[1]: gw/b")
        );
    }

    #[test]
    fn fewer_models_fail_and_an_unparsable_candidate_fails_without_an_error() {
        let r = validate(BEFORE, &BEFORE.replace("      - id: m2\n", ""), None).unwrap();
        assert!(
            r.problems.iter().any(|p| p == "fewer models (3 < 4)"),
            "{:?}",
            r.problems
        );
        let r = validate(BEFORE, "providers: [unclosed", None).unwrap();
        assert!(!r.ok());
        assert!(r.problems[0].starts_with("candidate models.yml: not valid YAML"));
    }

    #[test]
    fn valid_yaml_parses_and_bad_current_or_config_yaml_is_an_error() {
        let old = roster(BEFORE, "current models.yml").unwrap();
        assert_eq!(old.len(), 2);
        assert!(old["gw"].contains("a") && old["local"].contains("m2"));
        assert_eq!(references(CONFIG).unwrap().len(), 7);
        let e = validate("providers: [unclosed", BEFORE, None).unwrap_err();
        assert!(e.starts_with("current models.yml: not valid YAML"), "{e}");
        let e = validate(BEFORE, BEFORE, Some("modelRoles: {")).unwrap_err();
        assert!(e.starts_with("config.yml: not valid YAML"), "{e}");
        let e = roster("providers: [a, b]", "candidate models.yml").unwrap_err();
        assert_eq!(e, "candidate models.yml: `providers` is not a mapping");
    }

    #[test]
    fn a_role_reference_that_stops_resolving_fails() {
        // a is swapped for y: gw/a is modelRoles.default and the head of a chain.
        let after = BEFORE.replace("      a: {}\n", "      y: {}\n");
        let r = validate(BEFORE, &after, Some(CONFIG)).unwrap();
        assert!(!r.ok());
        assert_eq!(
            r.broken,
            vec![("modelRoles.default".to_owned(), "gw/a".to_owned())]
        );
        assert!(
            r.problems
                .iter()
                .any(|p| p == "1 config.yml reference(s) no longer resolve"),
            "{:?}",
            r.problems
        );
    }

    #[test]
    fn per_provider_counts_track_additions_and_removals_separately() {
        // gw: a kept, b removed, c and d added; local: m2 removed; new: n1 added.
        let after = "\
providers:
  gw:
    modelOverrides:
      a: {}
      c: {}
      d: {}
  local:
    models:
      - id: m1
  new:
    models:
      - id: n1
";
        let r = validate(BEFORE, after, None).unwrap();
        let counts: Vec<_> = r
            .providers
            .iter()
            .map(|p| (p.provider.as_str(), p.before, p.after, p.added, p.removed))
            .collect();
        assert_eq!(
            counts,
            vec![
                ("gw", Some(2), Some(3), 2, 1),
                ("local", Some(2), Some(1), 0, 1),
                ("new", None, Some(1), 1, 0),
            ]
        );
        assert!(r.ok(), "{:?}", r.problems);
        let out = r.render();
        assert!(out.contains("+2 -1") && out.contains("+0 -1") && out.contains("+1 -0"));
    }

    #[test]
    fn no_value_is_ever_printed() {
        let after = BEFORE.replace("      b: {}\n", "      z: {}\n");
        let r = validate(BEFORE, &after, Some(CONFIG)).unwrap();
        assert!(!r.render().contains("sk-secret"));
    }
}
