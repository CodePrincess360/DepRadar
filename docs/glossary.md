# Glossary

Short definitions of the domain terms used across DepRadar. Each entry links to the code that implements or defines the concept.

## Typosquat

A malicious package name that imitates a popular package by a small edit — a swapped, inserted, deleted, or doubled character (e.g. `lodahs` for `lodash`). DepRadar flags candidate names whose edit distance to a popular package falls within the configured threshold.

Implementation: [`src/typosquat/scanner.rs`](../src/typosquat/scanner.rs)

## Combosquat

A package name that appends or prepends a "bait" word to a popular package name (e.g. `lodash-utils`, `react-helper`). Because the base name is intact, combosquats are harder to spot than single-character typosquats.

Implementation: [`src/typosquat/combosquat.rs`](../src/typosquat/combosquat.rs)

## Homoglyph

A package name that substitutes visually similar characters from other scripts or Unicode blocks (e.g. Cyrillic `а` for Latin `a`) to impersonate a popular package. DepRadar normalizes names to detect these look-alikes.

Implementation: [`src/typosquat/homoglyph.rs`](../src/typosquat/homoglyph.rs)

## Bait word

A generic, trust-signalling word (such as `utils`, `helper`, `official`, `core`, `sdk`) that attackers append to a popular package name to make a combosquat look legitimate. The bait-word list drives combosquat detection.

Implementation: [`src/typosquat/combosquat.rs`](../src/typosquat/combosquat.rs)

## Popularity rank

The position of a package in the popularity dataset used as the reference set for typosquat detection. Lower ranks mean more popular packages, which are the most likely impersonation targets.

Implementation: [`src/typosquat/dataset.rs`](../src/typosquat/dataset.rs)

## Dataset staleness

A measure of how old the popularity dataset is relative to the current time. A stale dataset can miss newly popular packages and produce false positives or false negatives; DepRadar surfaces staleness so operators can refresh the data.

Implementation: [`src/typosquat/dataset.rs`](../src/typosquat/dataset.rs)

## `proof_ref`

An opaque reference to the on-chain proof (or proof commitment) that backs a review decision. It is stored with the review record and can be used to verify that a decision was made against a specific, immutable input.

Implementation: [`contracts/deprader_router/src/lib.rs`](../contracts/deprader_router/src/lib.rs)

## Review window

The time period during which a submitted review can be challenged or finalized. Decisions outside the window are considered settled; decisions inside it may still be disputed.

Implementation: [`contracts/deprader_router/src/lib.rs`](../contracts/deprader_router/src/lib.rs)