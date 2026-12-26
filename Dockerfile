FROM --platform=$BUILDPLATFORM rust:1-slim-bookworm AS build
WORKDIR /workspace
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends \
      gcc-aarch64-linux-gnu \
      libc6-dev-arm64-cross \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY server/Cargo.toml server/Cargo.toml
COPY client/src-tauri/Cargo.toml client/src-tauri/Cargo.toml
COPY client/src-tauri/build.rs client/src-tauri/build.rs
COPY client/src-tauri/src client/src-tauri/src
COPY server/src server/src
COPY server/schema.sql server/schema.sql
RUN if [ "$TARGETARCH" = "arm64" ]; then \
      rustup target add aarch64-unknown-linux-gnu && \
      CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
      AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar \
      CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
        cargo build --locked --release -p hackforum-server \
          --target aarch64-unknown-linux-gnu && \
      install -D target/aarch64-unknown-linux-gnu/release/hackforum-server /out/hackforum-server; \
    else \
      cargo build --locked --release -p hackforum-server && \
      install -D target/release/hackforum-server /out/hackforum-server; \
    fi
RUN mkdir /data && chown 10001:10001 /data

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /out/hackforum-server ./hackforum-server
COPY --from=build --chown=10001:10001 /data /data
COPY server/static ./static
USER 10001:10001
ENV BIND_ADDR=0.0.0.0:3000 DB_PATH=/data/forum.db
EXPOSE 3000
CMD ["./hackforum-server"]

