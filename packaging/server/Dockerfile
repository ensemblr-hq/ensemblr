# The Sync server's image (ADR 0065): `concierge-server` on distroless, running
# as a user that isn't root. Build it from the repository root:
#
#   docker build -f packaging/server/Dockerfile -t concierge-server:dev .
#
# `just server-image` runs that, and the `server-v<version>` release workflow
# builds and pushes it.
#
# SQLite is bundled and TLS is rustls, so the binary links nothing beyond
# glibc and libgcc. The builder and the runtime are both Debian 12, so the
# glibc they share is the same.
#
# Both base images are pinned by the digest of their multi-platform index, so a
# rebuild of a tag gets the same bases. To bump them, resolve the tags again
# (anonymously, so a stale login can't get in the way) and paste the digests:
#
#   docker buildx imagetools inspect rust:1-bookworm
#   docker buildx imagetools inspect gcr.io/distroless/cc-debian12:nonroot
#
# The first line of each answer's `Digest:` is the one. Bump them when a Rust
# or Debian security release matters, and when `rust-toolchain.toml` moves
# past the Rust the pinned image carries (the build installs the pinned
# channel on top either way).

FROM rust:1-bookworm@sha256:114c7a4425406451c2866b6aafe69fe29b1b298832db1277d411ac73c82d04d6 AS builder

WORKDIR /src

# The toolchain the repository pins. rust-toolchain.toml also lists the
# components a developer wants (clippy, rust-analyzer, rust-src); a build
# needs none of them, so install the channel alone and name it with
# RUSTUP_TOOLCHAIN, which rustup prefers to the file.
COPY rust-toolchain.toml ./
RUN channel=$(sed -n 's/^channel *= *"\(.*\)"$/\1/p' rust-toolchain.toml) \
    && test -n "$channel" \
    && rustup toolchain install "$channel" --profile minimal --no-self-update \
    && echo "$channel" > /rust-channel

COPY . .

# The registry and the target directory stay in BuildKit's caches between
# builds. The target directory isn't part of the image, so the binary is
# copied out in the same step.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    RUSTUP_TOOLCHAIN=$(cat /rust-channel) \
        cargo build --release --locked -p ensemblr-server --bin concierge-server \
    && install -D target/release/concierge-server /out/usr/local/bin/concierge-server

# Distroless has no shell to make the state directory with, and a volume takes
# its ownership from the image, so make it here for the user the runtime runs
# as (distroless's `nonroot`, 65532).
RUN install -d -m 0750 -o 65532 -g 65532 /out/var/lib/concierge-server

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f

LABEL org.opencontainers.image.title="concierge-server" \
      org.opencontainers.image.description="Concierge's Sync server" \
      org.opencontainers.image.source="https://github.com/ensemblr-hq/ensemblr"

COPY --from=builder /out/usr/local/bin/concierge-server /usr/local/bin/concierge-server
COPY --from=builder --chown=65532:65532 /out/var/lib/concierge-server /var/lib/concierge-server

# The server listens on 127.0.0.1:8470 unless its config says otherwise, and a
# published port can't reach that inside a container: the mounted config sets
# `listen = "0.0.0.0:8470"`. It speaks plain HTTP; a reverse proxy puts TLS in
# front of it (packaging/server/README.md).
EXPOSE 8470

# The database, `/var/lib/concierge-server/concierge.db` unless the config
# moves it.
VOLUME /var/lib/concierge-server

USER nonroot

ENTRYPOINT ["concierge-server"]
CMD ["serve", "--config", "/etc/concierge-server/config.toml"]
