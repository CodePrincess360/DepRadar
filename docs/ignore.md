# `.depradarignore` format reference

DepRadar reads an optional `.depradarignore` file from the root of the scanned project. It lets you suppress findings for specific dependencies — for example, when a vulnerability is a false positive, when the affected code path is not used, or when a fix is not yet available and the risk has been accepted.

This document describes the file's syntax, the fields it supports, and how expiry and reasons are handled.

## File location

Place the file at the root of the repository being scanned:

```
<project-root>/.depradarignore
```

The file is optional. If it is absent, no findings are suppressed.

## Syntax

The file is line-oriented plain text:

- Blank lines are ignored.
- Lines whose first non-whitespace character is `#` are comments and are ignored.
- Each remaining line is a single entry.
- Leading and trailing whitespace on a line is trimmed.
- Entries are separated by whitespace into fields; the first field is the package name and the remaining fields are `key=value` pairs.

### Entry format

```
<package> [key=value ...]
```

### Supported fields

| Field     | Required | Description                                                                 |
|-----------|----------|-----------------------------------------------------------------------------|
| `package` | Yes      | The dependency name to suppress, as it appears in the manifest (first token on the line). |
| `reason`  | Yes      | Free-text justification for the suppression. Must be non-empty.             |
| `expires` | No       | Expiry date in `YYYY-MM-DD` form. After this date the entry no longer suppresses findings. |

Unknown fields are rejected, and an entry that is missing a required field or has a malformed value is reported as an error rather than silently ignored.

## Examples

### Suppress a dependency with a reason

```
# Accepted risk: not reachable from our code paths
lodash reason="vulnerable function is not used; tracked in SEC-1234"
```

### Suppress with an expiry date

```
# Temporary suppression until the upstream fix lands
minimist reason="fix pending upstream release" expires=2025-06-30
```

### Multiple entries

```
# False positives
request reason="advisory applies to a different package with the same name"

# Accepted risks with review dates
axios reason="mitigation in place at the gateway" expires=2025-03-31
left-pad reason="dev-only dependency, not shipped" expires=2025-12-31
```

### Comments and blank lines

```
# This is a comment and is ignored

lodash reason="not reachable" expires=2025-09-01

# Another comment
```

## Expiry rules

- `expires` must be a valid calendar date written as `YYYY-MM-DD`.
- An entry is **active** through the end of its expiry date (inclusive) and **expired** starting the following day.
- Expired entries no longer suppress findings: the finding reappears in scan output.
- Expired entries are not deleted automatically. Remove them from the file once they are no longer needed, or update the date if the suppression is still justified.
- Entries without an `expires` field never expire. Use them sparingly and always include a `reason`.

## Reason requirements

Every entry must include a non-empty `reason`. The reason is recorded alongside the suppression so that reviewers can understand why a finding was accepted. Entries without a reason are rejected.

## Validation errors

If the file contains a malformed line — an unknown field, a missing `reason`, or an invalid `expires` date — DepRadar reports the error with the offending line so it can be corrected. Fix the entry or remove it, then re-run the scan.

## Related documentation

- [README](../README.md) — project overview and usage
- [CONTRIBUTING](../CONTRIBUTING.md) — how to contribute