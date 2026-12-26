FROM rust:1.94-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked
FROM debian:bookworm-slim
COPY --from=builder /src/target/release/lanyu-sync /usr/local/bin/
RUN mkdir /data && chown 65532:65532 /data
USER 65532:65532
WORKDIR /data
ENV LANYU_BIND=0.0.0.0:8787
EXPOSE 8787
ENTRYPOINT ["lanyu-sync"]
