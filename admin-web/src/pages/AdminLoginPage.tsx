// sd24 管理者ログイン画面
import { useEffect, useRef, useState } from "react";
import { adminLogin } from "../api/auth";
import { ApiClientError, setStoredToken } from "../api/client";

declare global {
  interface Window {
    google?: {
      accounts?: {
        id?: {
          initialize: (config: {
            client_id: string;
            callback: (response: { credential?: string }) => void;
          }) => void;
          renderButton: (
            parent: HTMLElement,
            options: { theme?: string; size?: string; width?: number },
          ) => void;
        };
      };
    };
  }
}

type AdminLoginPageProps = {
  onLoginSuccess: () => void;
  googleClientId?: string;
  devAuthEnabled?: boolean;
};

// backend/seed/dev.sql の管理者 3 名と、backend/AGENTS.md の `dev:admin1:dev-admin@g.neec.ac.jp` に合わせる。
// 管理者は最初のログインの sub に結び付くので、ここが文書・seed とずれると curl で先にログインした後は
// このボタンが「管理者として登録されていない」になる(#145 のレビュー)。
const DEV_PRESETS = [
  { label: "管理者 太郎", sub: "admin1", email: "dev-admin@g.neec.ac.jp" },
  { label: "管理者 花子", sub: "admin2", email: "dev-admin2@g.neec.ac.jp" },
  { label: "管理者 次郎", sub: "admin3", email: "dev-admin3@g.neec.ac.jp" },
];

export function AdminLoginPage({
  onLoginSuccess,
  googleClientId = import.meta.env.VITE_GOOGLE_CLIENT_ID ?? "",
  devAuthEnabled = import.meta.env.DEV,
}: AdminLoginPageProps) {
  const gisButtonRef = useRef<HTMLDivElement | null>(null);
  const [devSub, setDevSub] = useState(DEV_PRESETS[0].sub);
  const [devEmail, setDevEmail] = useState(DEV_PRESETS[0].email);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submitIdToken(idToken: string) {
    setLoading(true);
    setError(null);
    try {
      const outcome = await adminLogin(idToken);
      switch (outcome.status) {
        case "success":
          setStoredToken(outcome.token);
          onLoginSuccess();
          return;
        case "not_school_account":
          setError("学内アカウント(@g.neec.ac.jp)でログインしてください。");
          return;
        case "not_registered":
          setError("管理者として登録されていないアカウントです。");
          return;
        case "suspended":
          setError("この管理者アカウントは停止中のためログインできません。");
          return;
      }
    } catch (e: unknown) {
      if (e instanceof ApiClientError) {
        setError(`ログインに失敗しました: ${e.message}`);
      } else {
        setError("通信エラーが発生しました。");
      }
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    if (!googleClientId || !gisButtonRef.current) return;
    const target = gisButtonRef.current;

    const initGis = () => {
      const gis = window.google?.accounts?.id;
      if (!gis) return;
      gis.initialize({
        client_id: googleClientId,
        callback: (response) => {
          if (response.credential) {
            void submitIdToken(response.credential);
          } else {
            setError("Google 認証から ID トークンを取得できませんでした。");
          }
        },
      });
      target.innerHTML = "";
      gis.renderButton(target, { theme: "outline", size: "large", width: 280 });
    };

    if (window.google?.accounts?.id) {
      initGis();
      return;
    }

    const existing = document.querySelector<HTMLScriptElement>(
      'script[src="https://accounts.google.com/gsi/client"]',
    );
    if (existing) {
      existing.addEventListener("load", initGis);
      return () => existing.removeEventListener("load", initGis);
    }

    const script = document.createElement("script");
    script.src = "https://accounts.google.com/gsi/client";
    script.async = true;
    script.defer = true;
    script.addEventListener("load", initGis);
    document.head.appendChild(script);
    return () => script.removeEventListener("load", initGis);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [googleClientId]);

  function handleDevSubmit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const sub = devSub.trim();
    const email = devEmail.trim();
    if (!sub || !email) {
      setError("sub とメールアドレスを入力してください。");
      return;
    }
    void submitIdToken(`dev:${sub}:${email}`);
  }

  return (
    <main className="login-container">
      <section className="card login-card">
        <h1>kamatta 管理者ログイン</h1>
        <p className="muted">学内 Google アカウント(@g.neec.ac.jp)でログインしてください。</p>

        {error && (
          <p role="alert" className="alert-error">
            {error}
          </p>
        )}

        <div className="gis-section">
          {googleClientId ? (
            <div ref={gisButtonRef} data-testid="gis-button-container" />
          ) : (
            <p className="muted">
              Google ログインを使うには <code>VITE_GOOGLE_CLIENT_ID</code> を設定してください。
            </p>
          )}
        </div>

        {devAuthEnabled && (
          <section className="dev-login-section" aria-label="開発用ログイン">
            <h2>開発用ログイン (KAMATTA_DEV_AUTH=1)</h2>
            <div className="preset-row">
              {DEV_PRESETS.map((p) => (
                <button
                  key={p.email}
                  type="button"
                  className="btn-secondary"
                  onClick={() => {
                    setDevSub(p.sub);
                    setDevEmail(p.email);
                  }}
                >
                  {p.label}
                </button>
              ))}
            </div>
            <form onSubmit={handleDevSubmit} className="stack-form">
              <label>
                sub
                <input
                  type="text"
                  value={devSub}
                  onChange={(e) => setDevSub(e.target.value)}
                  disabled={loading}
                />
              </label>
              <label>
                メールアドレス
                <input
                  type="email"
                  value={devEmail}
                  onChange={(e) => setDevEmail(e.target.value)}
                  disabled={loading}
                />
              </label>
              <button type="submit" className="btn-primary" disabled={loading}>
                {loading ? "ログイン中..." : "開発用ログイン"}
              </button>
            </form>
          </section>
        )}
      </section>
    </main>
  );
}
