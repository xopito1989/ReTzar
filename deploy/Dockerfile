# retzar-lobby and retzar-relay in one image: compose.yml starts each in its
# own container. Only the servers are built, so no game data is needed.
FROM rust:1.99-slim-bookworm AS build
# The game's library, which the servers share, is built against ALSA; the
# servers themselves do not use it.
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libasound2-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN cargo build --release --locked --no-default-features \
        --bin retzar-lobby --bin retzar-relay

FROM debian:bookworm-slim
COPY --from=build /src/target/release/retzar-lobby /src/target/release/retzar-relay /usr/local/bin/
# compose.yml replaces it with the owner of the secrets' folder.
USER 65534:65534
CMD ["retzar-lobby"]
