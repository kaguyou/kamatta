# kamatta API のコンテナ(ADR-0005: Cloud Run で動かす)。
# 2 段構え: 1 段目で静的にビルド、2 段目は実行ファイルだけの小さいイメージ。
# ビルド: podman build -t kamatta-backend backend   起動: podman run -e PORT=8080 -p 8080:8080 kamatta-backend

FROM rust:1-bookworm AS build
WORKDIR /src
# 依存だけ先にビルドしてキャッシュに乗せる(ソースを変えても依存の再ビルドが要らない)
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs && echo '' > src/lib.rs \
 && cargo build --release --locked
COPY . .
# COPY はホストの古い mtime を持ち込むので、cargo が「変更なし」と誤判定して仮の main のまま出荷しかける。
# ソースを touch し、仮ビルドの成果物を消して、必ず本物を再ビルドさせる
RUN find src -type f -exec touch {} + \
 && rm -rf target/release/.fingerprint/kamatta-backend-* target/release/deps/kamatta_backend* target/release/kamatta-backend \
 && cargo build --release --locked

# 実行イメージ。シェル無し・root 無し。CA 証明書は Google / Supabase への HTTPS に必要
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/kamatta-backend /usr/local/bin/kamatta-backend
ENV PORT=8080 RUST_LOG=info
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/usr/local/bin/kamatta-backend"]
