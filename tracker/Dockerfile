FROM rust:1-bookworm AS build
WORKDIR /src
ARG PARALLAX_RELEASE_PUBKEY
RUN test -n "${PARALLAX_RELEASE_PUBKEY:-}" || (echo "PARALLAX_RELEASE_PUBKEY is required" >&2; exit 1)
ENV PARALLAX_RELEASE_PUBKEY=${PARALLAX_RELEASE_PUBKEY}
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p parallax-server \
    && grep -aF "$PARALLAX_RELEASE_PUBKEY" /src/target/release/parallax-server >/dev/null \
    && cp /src/target/release/parallax-server /parallax-server

FROM scratch AS server-binary
COPY --from=build /parallax-server /parallax-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 parallax
COPY --from=build /parallax-server /usr/local/bin/parallax-server
USER parallax
ENV BIND=0.0.0.0:8787
EXPOSE 8787
CMD ["parallax-server"]
