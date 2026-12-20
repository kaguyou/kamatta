// sd24 管理者ログイン画面
import { useEffect, useRef, useState } from "react";
import { adminLogin } from "../api/auth";
import { ApiClientError, setStoredToken } from "../api/client";
import { GoogleIcon } from "../components/icons";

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
      // デザインのボタンと同じ幅(440 - 32×2)。高さは公式ボタンの最大(large)
      gis.renderButton(target, { theme: "outline", size: "large", width: 376 });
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

  // デザインのボタンを押したとき。公式ボタンを重ねていれば押されるのは公式ボタンなので、ここへ来るのは未設定のときだけ
  function handleDesignButtonClick() {
    if (!googleClientId) {
      setError("Google ログインを使うには VITE_GOOGLE_CLIENT_ID を設定してください。");
    }
  }

  return (
    <main className="lg-wrap">
      <div className="card lg-card">
        <div className="lg-logo" />
        <div>
          <h1>学内SNS 管理</h1>
          <div className="mut">管理者のGoogleアカウントでログイン</div>
        </div>

        {error && (
          <div role="alert" className="t" style={{ color: "var(--danger-ink)" }}>
            {error}
          </div>
        )}

        <div className="gbtn-wrap">
          <button
            type="button"
            className="btn gbtn"
            disabled={loading}
            tabIndex={googleClientId ? -1 : undefined}
            aria-hidden={googleClientId ? true : undefined}
            onClick={handleDesignButtonClick}
          >
            <GoogleIcon />
            Googleでログイン
          </button>
          {googleClientId && (
            // 公式ボタン(GIS)を同じ場所に透明で重ね、押されたら公式の流れで ID トークンを受け取る(ADR-0108)
            <div className="gis-overlay" ref={gisButtonRef} data-testid="gis-button-container" />
          )}
        </div>

        <div className="mut" style={{ textAlign: "center" }}>
          管理者として登録された
          <br />
          @g.neec.ac.jp のアカウントのみ利用できます
        </div>
      </div>

      {devAuthEnabled && (
        // 開発用(import.meta.env.DEV のときだけ。本番ビルドには出ない。デザインには無い)
        <section
          className="card lg-card"
          style={{ padding: 24, gap: 12 }}
          aria-label="開発用ログイン"
        >
          <div className="b">開発用ログイン (KAMATTA_DEV_AUTH=1)</div>
          <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
            {DEV_PRESETS.map((p) => (
              <button
                key={p.email}
                type="button"
                className="btn s m"
                onClick={() => {
                  setDevSub(p.sub);
                  setDevEmail(p.email);
                }}
              >
                {p.label}
              </button>
            ))}
          </div>
          <form
            onSubmit={handleDevSubmit}
            style={{ display: "flex", flexDirection: "column", gap: 12 }}
          >
            <div className="fld">
              <label htmlFor="dev-sub">sub</label>
              <input
                id="dev-sub"
                className="in"
                type="text"
                value={devSub}
                onChange={(e) => setDevSub(e.target.value)}
                disabled={loading}
              />
            </div>
            <div className="fld">
              <label htmlFor="dev-email">メールアドレス</label>
              <input
                id="dev-email"
                className="in"
                type="email"
                value={devEmail}
                onChange={(e) => setDevEmail(e.target.value)}
                disabled={loading}
              />
            </div>
            <button type="submit" className="btn" disabled={loading}>
              {loading ? "ログイン中..." : "開発用ログイン"}
            </button>
          </form>
        </section>
      )}
    </main>
  );
}
