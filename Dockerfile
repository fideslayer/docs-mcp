# syntax=docker/dockerfile:1

FROM rust:slim-bookworm AS build
WORKDIR /src

# Copy the toolchain pin first so rustup installs 1.99.1 once and caches it.
COPY rust-toolchain.toml ./
RUN rustup show active-toolchain

COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked --bin fideslayer-docs-mcp

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates wget \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd --system docs && useradd --system --gid docs --no-create-home docs
COPY --from=build /src/target/release/fideslayer-docs-mcp /usr/local/bin/fideslayer-docs-mcp

ENV DOCS_MCP_BIND=0.0.0.0:8090
EXPOSE 8090
USER docs
ENTRYPOINT ["/usr/local/bin/fideslayer-docs-mcp"]
