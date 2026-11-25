# Builds the server from source, for hosts that build straight from the repo. deploy/Dockerfile is the other way:
# it packages a binary built on the host.
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p parallax-server -p parallax-release

# The client release this server hands out for installs and updates. Its signature is checked before it goes in.
ARG RELEASE_REPO=OWNER/parallax
ARG RELEASE_TAG=v0.1.19
RUN GH_REPO=$RELEASE_REPO PARALLAX_RELEASE=target/release/parallax-release PARALLAX_DOWNLOADS=/downloads \
    sh deploy/publish-release.sh $RELEASE_TAG

FROM debian:bookworm-slim
RUN useradd -r -u 10001 parallax
COPY --from=build /src/target/release/parallax-server /usr/local/bin/parallax-server
COPY --from=build /downloads /downloads
USER parallax
ENV BIND=0.0.0.0:8787 PARALLAX_DOWNLOADS=/downloads
EXPOSE 8787
CMD ["parallax-server"]
