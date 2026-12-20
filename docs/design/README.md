# Design Notes

Per-issue design notes and decision records for DepRadar. Each note captures the problem, the chosen approach, and the trade-offs considered at the time it was written.

| Note | Summary |
| --- | --- |
| [dataset-cache.md](dataset-cache.md) | Caching strategy for the vulnerability dataset so repeated scans avoid redundant downloads. |
| [damerau-levenshtein.md](damerau-levenshtein.md) | Using Damerau-Levenshtein distance for fuzzy package-name matching against known malicious names. |
| [ecosystem-scoped-scoring.md](ecosystem-scoped-scoring.md) | Scoping risk scores per ecosystem so thresholds and signals are not compared across package managers. |
| [pypi-name-normalization.md](pypi-name-normalization.md) | Normalizing PyPI package names (PEP 503) before matching and lookups. |
| [ci-success-job.md](ci-success-job.md) | A single aggregate CI job that reports overall success for branch protection. |
| [local-check-script.md](local-check-script.md) | A local script that runs the same checks as CI before pushing. |
| [progress-placeholders.md](progress-placeholders.md) | Conventions for placeholder entries in `PROGRESS.md` while work is in flight. |
| [depradar-in-contributing.md](depradar-in-contributing.md) | Documenting DepRadar-specific workflow guidance in `CONTRIBUTING.md`. |
| [remove-scan-binary.md](remove-scan-binary.md) | Removing the standalone scan binary in favor of the unified CLI entry point. |
| [single-lockfile-entry-point.md](single-lockfile-entry-point.md) | Resolving a single lockfile entry point per project to avoid duplicate scans. |
| [repo-scan-subcommand.md](repo-scan-subcommand.md) | Design of the `repo scan` subcommand for scanning an entire repository. |
| [ioc-rule-pack.md](ioc-rule-pack.md) | Structure and loading of the indicator-of-compromise rule pack. |

## Adding a note

Name the file after the topic (kebab-case, `.md`), add a row to the table above with a one-line summary, and link to it from any related docs.