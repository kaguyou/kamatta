import { useEffect, useState } from "react";
import { fetchHealth, type Health } from "./api/health";

// 最初の 1 画面: API の生存確認を表示する。管理者ログイン(sd24)はここを置き換える。
export function App() {
  const [health, setHealth] = useState<Health | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    fetchHealth().then(setHealth, (e: unknown) => setError(String(e)));
  }, []);

  return (
    <main>
      <h1>kamatta 管理</h1>
      {error && <p role="alert">API に接続できない: {error}</p>}
      {health && (
        <p>
          API: {health.service} ({health.status})
        </p>
      )}
    </main>
  );
}
