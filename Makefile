# AGENTS.md §6 と一致させる。中身はプロジェクトに合わせて書き換える。
.PHONY: setup test lint gen-docs run

setup:
	@echo "TODO: 依存のインストール"

test:
	@echo "TODO: テスト実行"

lint:
	@echo "TODO: lint と型検査"

gen-docs:
	@echo "<!-- 自動生成。手で編集しない。再生成: make gen-docs -->" > docs/generated/db-schema.md
	@echo "# DB スキーマ" >> docs/generated/db-schema.md
	@echo "" >> docs/generated/db-schema.md
	@echo "TODO: スキーマ定義から生成する処理をここに書く" >> docs/generated/db-schema.md
	@echo "docs/generated/ を再生成した"

run:
	@echo "TODO: ローカル起動"
