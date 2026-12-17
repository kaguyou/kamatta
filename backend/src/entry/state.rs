//! ルータ全体の状態。機能ごとの依存(`app::<機能>::<機能>Deps`)をフィールドに足し、
//! `FromRef` でハンドラ・extractor が必要な分だけ取り出す。機能を足すときは、ここに 1 フィールドと 1 つの `FromRef` を足す。
use axum::extract::FromRef;

use crate::app::auth::AuthDeps;

#[derive(Clone)]
pub struct AppState {
    /// 認証(sd01。`Authenticated` もこれを使う)
    pub auth: AuthDeps,
}

impl FromRef<AppState> for AuthDeps {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}
