#!/usr/bin/env bash
# マイグレーションと DB(infra/DM)のテスト。make test-db(make test、make check)から呼ばれる。
#   1. 使い捨ての PostgreSQL 17(compose.yaml・本番の Supabase と同じメジャー版)をコンテナで立てる
#   2. backend/migrations/*.sql を番号の順に全部流す。1 本でも失敗したら落とす
#   3. backend/db-tests/*.sql を流す(RLS が無効な表が無いこと、制約ごとに違反する書き込みが弾かれること)
#   4. テーブルレイアウトの型・必須・初期値が、流した DB と同じか比べる(scripts/gen-table-layout.py --check-db)
#   5. 同じコンテナ内に新しい DB を作り、Rust の infra DB テスト(`backend/tests/infra_db.rs`)を回す
#
# 手元の DB(make db-up)には触らない。ホスト側は 127.0.0.1 の空きポートを自動で借りる。
# コンテナの道具(docker / podman)が無いときは、手元では大きく言って飛ばし、
# LINT_REQUIRE_TOOLS=1(CI の check.yml だけが立てる)では落とす(scripts/lint-repo.sh と同じ決まり)。
set -u
cd "$(dirname "$0")/.." || exit 1

image=docker.io/library/postgres:17-alpine
runtime="${CONTAINER:-}"
if [ -z "$runtime" ]; then
  if docker info >/dev/null 2>&1; then runtime=docker
  elif command -v podman >/dev/null 2>&1; then runtime=podman
  fi
fi
if [ -z "$runtime" ] || ! command -v "$runtime" >/dev/null 2>&1; then
  if [ "${LINT_REQUIRE_TOOLS:-}" = 1 ]; then
    echo "[test-db] コンテナの道具(docker / podman)が無い。CI では必ずマイグレーションのテストを回す" >&2
    exit 1
  fi
  echo "[test-db] !!! スキップ: コンテナの道具(docker / podman)が無いので、マイグレーションをテストしていない !!!" >&2
  exit 0
fi

name="kamatta-test-db-$$"
# 終わったら(落ちても)コンテナを消す
trap '"$runtime" rm -f "$name" >/dev/null 2>&1' EXIT

"$runtime" run -d --rm --name "$name" -p 127.0.0.1::5432 -e POSTGRES_PASSWORD=test "$image" >/dev/null || {
  echo "[test-db] PostgreSQL のコンテナを起動できなかった($runtime run $image)" >&2
  exit 1
}

# 初回の起動は、初期化のために一度止まって立ち上がり直す。外から(TCP で)つながるまで待つ
ready=0
for _ in $(seq 1 120); do
  if "$runtime" exec "$name" pg_isready -h 127.0.0.1 -U postgres -q 2>/dev/null; then ready=1; break; fi
  sleep 0.5
done
[ "$ready" -eq 1 ] || { echo "[test-db] PostgreSQL が 60 秒たっても立ち上がらない" >&2; "$runtime" logs "$name" >&2; exit 1; }

psql() { "$runtime" exec -i "$name" psql -X -q -v ON_ERROR_STOP=1 -h 127.0.0.1 -U postgres "$@"; }

n=0
for f in backend/migrations/*.sql; do
  if ! out=$(psql --single-transaction < "$f" 2>&1); then
    echo "[test-db] マイグレーション $f が失敗した:" >&2
    printf '%s\n' "$out" >&2
    exit 1
  fi
  n=$((n + 1))
done
echo "[test-db] マイグレーション $n 本を流した($("$runtime" exec "$name" postgres --version))"

status=0
for f in backend/db-tests/*.sql; do
  if out=$(psql < "$f" 2>&1); then
    # 通ったときは、最後の NOTICE(まとめの 1 行)だけを出す
    echo "[test-db] $f: ${out##*NOTICE:  }"
  else
    echo "[test-db] $f が落ちた:" >&2
    printf '%s\n' "$out" >&2
    status=1
  fi
done

# テーブルレイアウト(docs/generated/table-layout/)の型・必須・初期値が、流した DB と合っているか
. scripts/find-python.sh
if [ ${#PY[@]} -gt 0 ]; then
  columns=$(psql -At -c "
    SELECT c.relname, a.attname, format_type(a.atttypid, a.atttypmod), a.attnotnull, coalesce(pg_get_expr(d.adbin, d.adrelid), '')
      FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid
      LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
     WHERE c.relnamespace = 'public'::regnamespace AND c.relkind = 'r' AND a.attnum > 0 AND NOT a.attisdropped") || status=1
  printf '[test-db] '
  printf '%s\n' "$columns" | "${PY[@]}" scripts/gen-table-layout.py --check-db || status=1
else
  echo "[test-db] !!! スキップ: Python 3 が無いので、テーブルレイアウトと DB を比べていない !!!" >&2
fi

# Rust の infra DB テスト(上の検査が全部通ったときだけ)
if [ "$status" -eq 0 ]; then
  host_port=$("$runtime" port "$name" 5432/tcp 2>/dev/null | awk -F: 'NR==1 {print $NF}')
  if [ -z "$host_port" ]; then
    echo "[test-db] コンテナのポートを取得できなかった($runtime port $name 5432/tcp)" >&2
    exit 1
  fi
  if ! psql -c "CREATE DATABASE kamatta_infra_test;" >/dev/null 2>&1; then
    echo "[test-db] infra テスト用の DB を作れなかった" >&2
    exit 1
  fi
  echo "[test-db] infra DB テストを実行する(127.0.0.1:${host_port}/kamatta_infra_test)"
  if ! (cd backend && KAMATTA_TEST_DATABASE_URL="postgresql://postgres:test@127.0.0.1:${host_port}/kamatta_infra_test" \
        cargo test --test infra_db -- --ignored --test-threads=1); then
    echo "[test-db] infra DB テストが落ちた" >&2
    status=1
  fi
fi
exit "$status"
