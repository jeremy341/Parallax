FROM rust:1-bookworm AS build
WORKDIR /src
COPY parallax-kairos/ ./
RUN cargo build --locked --release -p parallax-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home parallax
COPY --from=build /src/target/release/parallax-server /usr/local/bin/parallax-server
COPY deploy/entrypoint.sh /usr/local/bin/parallax-entrypoint
RUN chmod 0755 /usr/local/bin/parallax-entrypoint
USER 10001:10001
ENV BIND=0.0.0.0:8787
EXPOSE 8787
ENTRYPOINT ["parallax-entrypoint"]
CMD ["serve"]
