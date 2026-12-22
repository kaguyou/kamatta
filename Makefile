# AGENTS.md §6 と一致させる。完了の判定は `make check` 1 本(ADR-0002)。
# 3 つのサブプロジェクト(ADR-0004): backend(Rust) / admin-web(TypeScript) / android(Kotlin)
.PHONY: setup check lint deps test gen-docs gen-seqdiag gen-classdiag run-backend run-admin-web run-android \
        lint-repo lint-backend lint-admin-web lint-android test-backend test-db test-admin-web test-android adr-list \
        db-up db-down db-seed container-socket container-build container-run

# シーケンス図の元 PDF。図を直したら `make gen-seqdiag SEQDIAG_PDF=<新しい PDF>` で写しを作り直す
SEQDIAG_PDF ?= $(HOME)/Downloads/シーケンス図_画面ごと_全42枚_修正版20.pdf
# クラス図(docs/design-docs/classdiag/*.puml)を描く PlantUML。無ければ gen-classdiag は大きく警告して飛ばす
PLANTUML_JAR ?= $(HOME)/.local/share/plantuml/plantuml.jar

# コンテナの道具。Docker のデーモンに触れなければ Podman を使う(どちらも compose.yaml を読める)
CONTAINER := $(shell docker info >/dev/null 2>&1 && echo docker || echo podman)

# Android は SDK がある環境でだけ検査できる。無いときは「スキップした」と大きく出す(黙って成功しない)
ANDROID_SDK := $(or $(ANDROID_HOME),$(ANDROID_SDK_ROOT),$(shell sed -n 's/^sdk.dir=//p' android/local.properties 2>/dev/null))

setup:
	cd backend && cargo fetch
	cd admin-web && npm ci --no-fund --no-audit
	@if [ ! -f android/local.properties ] && [ -n "$(ANDROID_SDK)" ]; then echo "sdk.dir=$(ANDROID_SDK)" > android/local.properties; fi
	@[ -n "$(ANDROID_SDK)" ] || echo "[setup] Android SDK が見つからない。android/local.properties に sdk.dir=... を書くと Android も検査できる"

# 完了の判定はこれ 1 本。lint → 依存の向き → テストの順に回す
check: lint deps test

lint: lint-repo lint-backend lint-admin-web lint-android
test: test-backend test-db test-admin-web test-android

deps:
	@./scripts/check-deps.sh

# --- リポジトリ全体 -------------------------------------------------------------
lint-repo:
	@./scripts/lint-repo.sh

# ADR の一覧を表で出す(番号・題名・状態・日付を各ファイルから読む。索引に手書きの表は置かない: ADR-0120)
adr-list:
	@./scripts/adr-list.sh

# --- backend (Rust) -------------------------------------------------------------
lint-backend:
	cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings

test-backend:
	cd backend && cargo test

# マイグレーションを使い捨ての PostgreSQL 17 に全部流し、RLS と制約を確かめる(backend/db-tests/)。
# 手元の DB(make db-up)には触らない。docker / podman が無ければ大きく言って飛ばす(CI では落とす)
test-db:
	@CONTAINER=$(CONTAINER) ./scripts/test-migrations.sh

run-backend:
	cd backend && RUST_LOG=$${RUST_LOG:-info} cargo run

# --- admin-web (TypeScript) -----------------------------------------------------
lint-admin-web:
	cd admin-web && npm run --silent lint && npm run --silent typecheck

test-admin-web:
	cd admin-web && npm test --silent

run-admin-web:
	cd admin-web && npm run dev

# --- android (Kotlin / Compose Multiplatform) -----------------------------------
lint-android:
	@if [ -n "$(ANDROID_SDK)" ]; then cd android && ./gradlew -q :shared:compileCommonMainKotlinMetadata :androidApp:lintDebug && echo "[android] lint: 問題なし"; \
	else echo "[android] !!! スキップ: Android SDK が無いので lint していない !!!"; fi

test-android:
	@if [ -n "$(ANDROID_SDK)" ]; then cd android && ./gradlew -q :shared:testAndroidHostTest :androidApp:testDebugUnitTest && echo "[android] test: 通過"; \
	else echo "[android] !!! スキップ: Android SDK が無いのでテストしていない !!!"; fi

run-android:
	cd android && ./gradlew :androidApp:installDebug

# --- DB(ローカル。本番は Supabase: ADR-0005) ----------------------------------
# Podman の compose はソケット経由で話すので、先に起動しておく(Docker なら不要)
container-socket:
	@[ "$(CONTAINER)" = docker ] || systemctl --user start podman.socket 2>/dev/null || true

db-up: container-socket
	$(CONTAINER) compose up -d --wait db
	@echo "DATABASE_URL=postgresql://kamatta:kamatta@localhost:5432/kamatta"

db-down: container-socket
	$(CONTAINER) compose down

db-seed: container-socket
	$(CONTAINER) compose exec -T db psql -X -v ON_ERROR_STOP=1 -U kamatta -d kamatta < backend/seed/dev.sql
	@echo "[db-seed] backend/seed/dev.sql を読み込んだ"

# --- コンテナ(本番は Cloud Run: ADR-0005、デプロイは .github/workflows/deploy.yml) -----
container-build:
	$(CONTAINER) build -t kamatta-backend backend

container-run: container-build
	$(CONTAINER) run --rm -e PORT=8080 -p 8080:8080 kamatta-backend

# --- 生成物 ---------------------------------------------------------------------
# シーケンス図の元 PDF は持っている人が限られる。無ければ大きく警告して飛ばし、DB スキーマとクラス図は作る
# (図だけ作り直す `make gen-seqdiag` は、PDF が無ければ失敗する)
gen-docs: gen-classdiag
	@if [ -f "$(SEQDIAG_PDF)" ]; then $(MAKE) --no-print-directory gen-seqdiag; \
	 else echo "WARNING: SEQDIAG_PDF=$(SEQDIAG_PDF) が無いので docs/references/seqdiag/ は作り直さない(make gen-seqdiag SEQDIAG_PDF=<PDF>)" >&2; fi
	@./scripts/gen-db-schema.sh > docs/generated/db-schema.md
	@echo "docs/generated/db-schema.md を再生成した"
	@bash -c '. scripts/find-python.sh; "$${PY[@]}" scripts/gen-table-layout.py'
	@echo "docs/generated/table-layout/*.md を再生成した"

# 日本語フォントの無い環境で作ると、文字の幅が狭く測られて SVG の文字がつぶれる(make lint-repo が見つけて落とす)
gen-classdiag:
	@if [ -f "$(PLANTUML_JAR)" ]; then \
	   java -Djava.awt.headless=true -jar "$(PLANTUML_JAR)" -tsvg -charset UTF-8 -o ../../generated/classdiag docs/design-docs/classdiag/*.puml \
	   && echo "docs/generated/classdiag/*.svg を再生成した"; \
	 else echo "WARNING: PLANTUML_JAR=$(PLANTUML_JAR) が無いのでクラス図を描かない。docs/design-docs/classdiag/README.md を見て入れる" >&2; fi

gen-seqdiag:
	@[ -f "$(SEQDIAG_PDF)" ] || { echo "SEQDIAG_PDF=$(SEQDIAG_PDF) が無い。make gen-seqdiag SEQDIAG_PDF=<PDF>" >&2; exit 1; }
	python3 -P scripts/seqdiag/to_markdown.py "$(SEQDIAG_PDF)" docs/references/seqdiag
