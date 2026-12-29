# Multi-stage production build for Ateneo (Rust + Embedded PWA + Tesseract Spanish OCR + Poppler PDF)
FROM rust:1.85-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock* build.rs ./
COPY assets ./assets
COPY static ./static
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    tesseract-ocr \
    tesseract-ocr-spa \
    poppler-utils \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/ateneo /usr/local/bin/ateneo

ENV PORT=8080
ENV ATENEO_BIND_ALL=1
ENV ATENEO_DATA_DIR=/app/data

EXPOSE 8080
CMD ["ateneo", "--no-open"]
