FROM rust:1.98-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY src/ src/
COPY ui/ ui/
COPY resources/ resources/
RUN cargo build --locked --release && cargo test --locked --release && strip target/release/onehealth-web

FROM debian:bookworm-slim
LABEL org.opencontainers.image.source="https://github.com/mjason/onehealth" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.title="OneHealth Web"
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates tzdata libgcc-s1 libstdc++6 \
    && rm -rf /var/lib/apt/lists/* && install -d -o 10001 -g 10001 -m 0700 /data
COPY --from=builder /build/target/release/onehealth-web /usr/local/bin/onehealth-web
COPY LICENSE /usr/share/doc/onehealth/LICENSE
COPY ui/react/LICENSE /usr/share/doc/onehealth/React-LICENSE
ENV HOME=/data OH_DATA=/data/library OH_BIND=0.0.0.0:8731 OH_UPLOAD_BIND=0.0.0.0:8732 OH_UPLOAD_URL=http://127.0.0.1:8732/apple TZ=Asia/Shanghai
WORKDIR /opt/onehealth
USER 10001:10001
VOLUME ["/data"]
EXPOSE 8731 8732
ENTRYPOINT ["/usr/local/bin/onehealth-web"]
