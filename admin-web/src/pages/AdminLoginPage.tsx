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
            options: {
              type?: string;
              theme?: string;
              size?: string;
              text?: string;
              shape?: string;
              logo_alignment?: string;
              width?: number;
              locale?: string;
            },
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
  /** GIS のスクリプトを待つ時間。過ぎても使えなければ読み込めなかったと出す */
  gisLoadTimeoutMs?: number;
};

const GIS_SCRIPT_SRC = "https://accounts.google.com/gsi/client";
const GIS_LOAD_ERROR =
  "Google ログインを読み込めませんでした。通信や拡張機能の設定を確かめて、再読み込みしてください。";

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
  gisLoadTimeoutMs = 10_000,
}: AdminLoginPageProps) {
  const gisButtonRef = useRef<HTMLDivElement | null>(null);
  const [gisFailed, setGisFailed] = useState(false);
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
    let done = false;

    // 読み込めなかったときは黙らずに知らせる(広告ブロック・通信の失敗。ADR-0108 の追記)
    const fail = () => {
      if (done) return;
      done = true;
      setGisFailed(true);
    };

    const initGis = () => {
      if (done) return;
      const gis = window.google?.accounts?.id;
      if (!gis) {
        fail();
        return;
      }
      done = true;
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
      // Google の公式ボタンをそのまま見える形で出す(ブランドの決まりとキーボード操作のため。ADR-0108 の追記)。
      // 幅はデザインのボタンと同じ 376px(カード 440 - 余白 32×2)、文言は「Google でログイン」
      gis.renderButton(target, {
        type: "standard",
        theme: "outline",
        size: "large",
        text: "signin_with",
        shape: "rectangular",
        logo_alignment: "center",
        width: 376,
        locale: "ja",
      });
    };

    if (window.google?.accounts?.id) {
      initGis();
      return;
    }

    const timer = window.setTimeout(() => {
      if (!window.google?.accounts?.id) fail();
    }, gisLoadTimeoutMs);

    let script = document.querySelector<HTMLScriptElement>(`script[src="${GIS_SCRIPT_SRC}"]`);
    if (!script) {
      script = document.createElement("script");
      script.src = GIS_SCRIPT_SRC;
      script.async = true;
      script.defer = true;
      document.head.appendChild(script);
    }
    const el = script;
    const onError = () => {
      // 次にこの画面を開いたときに読み込み直せるよう、失敗したタグは外す
      el.remove();
      fail();
    };
    el.addEventListener("load", initGis);
    el.addEventListener("error", onError);
    return () => {
      done = true;
      window.clearTimeout(timer);
      el.removeEventListener("load", initGis);
      el.removeEventListener("error", onError);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [googleClientId, gisLoadTimeoutMs]);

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

        {googleClientId ? (
          <>
            {/* Google の公式ボタン(GIS)。デザインのボタンの場所にそのまま出す(ADR-0108 の追記) */}
            {/* 読み込めなかったときは空の枠を詰め、ボタンの場所に知らせを出す */}
            <div
              className={gisFailed ? "gis-btn off" : "gis-btn"}
              ref={gisButtonRef}
              data-testid="gis-button-container"
            />
            {gisFailed && (
              <div role="alert" className="t" style={{ color: "var(--danger-ink)" }}>
                {GIS_LOAD_ERROR}
              </div>
            )}
          </>
        ) : (
          <div className="mut" style={{ textAlign: "center" }}>
            Google ログインを使うには VITE_GOOGLE_CLIENT_ID を設定してください。
          </div>
        )}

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
