# syntax=docker/dockerfile:1

# --- build stage -----------------------------------------------------------
FROM rust:1-bookworm AS builder

WORKDIR /build

# Cache dependency compilation: copy manifests first, then the sources.
COPY Cargo.toml Cargo.lock ./
COPY contracts ./contracts
COPY crates ./crates
COPY src ./src
COPY data ./data
COPY build.rs ./

# Only the CLI binary is needed in the runtime image.
RUN cargo build --locked --release --bin depradar

# --- runtime stage ---------------------------------------------------------
FROM debian:bookworm-slim AS runtime

# ca-certificates: OSV / registry lookups over HTTPS.
# libssl3 is not required (reqwest uses rustls).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /build/target/release/depradar /usr/local/bin/depradar

# Scan target mount point, e.g. `docker run --rm -v "$PWD:/src" <image> scan /src`.
WORKDIR /src

ENTRYPOINT ["depradar"]
CMD ["--help"]
