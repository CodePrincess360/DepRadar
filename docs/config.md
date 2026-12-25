# `depradar.toml` reference

`depradar` reads its configuration from a `depradar.toml` file. By default the
file is looked up in the current working directory; pass `--config <PATH>` to
point at a different file. Every key is optional — omitted keys fall back to
the defaults listed below.

Command line flags always take precedence over values in `depradar.toml`.

## Keys

| Key | Type | Accepted values | Default | Overriding CLI flag |
| --- | --- | --- | --- | --- |
| `registry` | string | Any registry URL | `https://registry.npmjs.org` | `--registry <URL>` |
| `ecosystem` | string | `npm`, `pypi`, `cargo`, `go` | `npm` | `--ecosystem <NAME>` |
| `manifest` | string | Path to a manifest file | `package.json` | `--manifest <PATH>` |
| `lockfile` | string | Path to a lockfile | `package-lock.json` | `--lockfile <PATH>` |
| `output` | string | `text`, `json`, `sarif` | `text` | `--format <FORMAT>` |
| `output_file` | string | Path to write the report to | *(stdout)* | `--output <PATH>` |
| `severity_threshold` | string | `low`, `moderate`, `high`, `critical` | `low` | `--severity <LEVEL>` |
| `fail_on` | string | `never`, `any`, `moderate`, `high`, `critical` | `any` | `--fail-on <LEVEL>` |
| `ignore` | array of strings | Package names or `name@version` specs | `[]` | `--ignore <SPEC>` (repeatable) |
| `ignore_file` | string | Path to a file of ignore specs, one per line | *(none)* | `--ignore-file <PATH>` |
| `include_dev` | boolean | `true`, `false` | `true` | `--no-dev` |
| `include_optional` | boolean | `true`, `false` | `true` | `--no-optional` |
| `include_peer` | boolean | `true`, `false` | `true` | `--no-peer` |
| `transitive` | boolean | `true`, `false` | `true` | `--no-transitive` |
| `timeout` | integer (seconds) | `1`–`600` | `30` | `--timeout <SECONDS>` |
| `retries` | integer | `0`–`10` | `3` | `--retries <COUNT>` |
| `concurrency` | integer | `1`–`64` | `8` | `--concurrency <COUNT>` |
| `cache_dir` | string | Path to the cache directory | Platform cache dir | `--cache-dir <PATH>` |
| `offline` | boolean | `true`, `false` | `false` | `--offline` |
| `color` | string | `auto`, `always`, `never` | `auto` | `--color <WHEN>` |
| `quiet` | boolean | `true`, `false` | `false` | `--quiet` |
| `verbose` | boolean | `true`, `false` | `false` | `--verbose` |

## Per-key details

### `registry`

Base URL of the package registry used to resolve advisories and package
metadata. Must be an absolute `http://` or `https://` URL.

```toml
registry = "https://registry.npmjs.org"
```

### `ecosystem`

Selects the package ecosystem to scan. Determines the default `manifest` and
`lockfile` names when those keys are not set.

```toml
ecosystem = "npm" # one of: npm, pypi, cargo, go
```

### `manifest`

Path to the manifest file to scan, relative to the directory containing
`depradar.toml` (or absolute). Defaults depend on `ecosystem`:

| Ecosystem | Default manifest |
| --- | --- |
| `npm` | `package.json` |
| `pypi` | `pyproject.toml` |
| `cargo` | `Cargo.toml` |
| `go` | `go.mod` |

### `lockfile`

Path to the lockfile used to resolve exact installed versions. Defaults depend
on `ecosystem`:

| Ecosystem | Default lockfile |
| --- | --- |
| `npm` | `package-lock.json` |
| `pypi` | `poetry.lock` |
| `cargo` | `Cargo.lock` |
| `go` | `go.sum` |

### `output`

Report format written to stdout (or to `output_file` when set).

```toml
output = "json" # one of: text, json, sarif
```

### `output_file`

When set, the report is written to this path instead of stdout. Parent
directories must already exist.

### `severity_threshold`

Advisories below this severity are omitted from the report entirely.

```toml
severity_threshold = "moderate" # one of: low, moderate, high, critical
```

### `fail_on`

Controls the process exit code. `never` always exits `0`; `any` exits non-zero
if any advisory is reported; the severity levels exit non-zero only when an
advisory at or above that level is found.

```toml
fail_on = "high" # one of: never, any, moderate, high, critical
```

### `ignore`

List of packages or `name@version` specs to suppress. A bare package name
ignores every advisory for that package; `name@version` ignores only that
exact version.

```toml
ignore = ["lodash", "minimist@1.2.5"]
```

### `ignore_file`

Path to a newline-delimited list of ignore specs. Blank lines and lines
starting with `#` are skipped. Entries are merged with `ignore`.

```toml
ignore_file = ".depradar-ignore"
```

### `include_dev`, `include_optional`, `include_peer`

Control which dependency groups are scanned. All default to `true`.

```toml
include_dev = false
include_optional = false
include_peer = false
```

### `transitive`

When `true`, advisories for transitive dependencies are reported in addition
to direct dependencies.

```toml
transitive = true
```

### `timeout`

Per-request timeout in seconds for registry calls. Must be between `1` and
`600`.

```toml
timeout = 30
```

### `retries`

Number of times a failed registry request is retried before giving up. Must be
between `0` and `10`.

```toml
retries = 3
```

### `concurrency`

Maximum number of concurrent registry requests. Must be between `1` and `64`.

```toml
concurrency = 8
```

### `cache_dir`

Directory used to cache registry responses. Defaults to the platform cache
directory (`$XDG_CACHE_HOME/depradar` on Linux, `~/Library/Caches/depradar` on
macOS, `%LOCALAPPDATA%\depradar` on Windows).

```toml
cache_dir = ".depradar-cache"
```

### `offline`

When `true`, `depradar` never makes network requests and serves results from
`cache_dir` only. Fails if a required entry is missing from the cache.

```toml
offline = false
```

### `color`

Controls ANSI color output in the `text` format. `auto` enables color only
when stdout is a TTY.

```toml
color = "auto" # one of: auto, always, never
```

### `quiet`

Suppresses progress and informational messages. The report itself is still
written.

```toml
quiet = false
```

### `verbose`

Enables debug-level logging on stderr.

```toml
verbose = false
```

## Complete example

```toml
# depradar.toml — full reference example

registry = "https://registry.npmjs.org"
ecosystem = "npm"
manifest = "package.json"
lockfile = "package-lock.json"

output = "json"
output_file = "depradar-report.json"

severity_threshold = "low"
fail_on = "high"

ignore = ["lodash", "minimist@1.2.5"]
ignore_file = ".depradar-ignore"

include_dev = true
include_optional = true
include_peer = true
transitive = true

timeout = 30
retries = 3
concurrency = 8
cache_dir = ".depradar-cache"
offline = false

color = "auto"
quiet = false
verbose = false
```

## See also

- [README](../README.md) — installation and quick start
- [CONTRIBUTING](../CONTRIBUTING.md) — development setup and contribution guidelines
- [PROGRESS](../PROGRESS.md) — project progress log
</｜｜DSML｜｜ parameter>
</｜｜DSML｜｜ invoke>
</｜｜DSML｜｜ calls>