//! ルータ全体の状態。機能ごとの依存(`app::<機能>::<機能>Deps`)をフィールドに足し、
//! `FromRef` でハンドラ・extractor が必要な分だけ取り出す。機能を足すときは、ここに 1 フィールドと 1 つの `FromRef` を足す。
use axum::extract::FromRef;

use crate::app::auth::AuthDeps;
use crate::app::register::RegisterDeps;
use crate::app::settings::SettingsDeps;

#[derive(Clone)]
pub struct AppState {
    /// 認証(sd01。`Authenticated` もこれを使う)
    pub auth: AuthDeps,
    /// アカウント新規登録(sd02)
    pub register: RegisterDeps,
    /// 設定(sd23)
    pub settings: SettingsDeps,
}

impl FromRef<AppState> for AuthDeps {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}

impl FromRef<AppState> for RegisterDeps {
    fn from_ref(state: &AppState) -> Self {
        state.register.clone()
    }
}

impl FromRef<AppState> for SettingsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.settings.clone()
    }
}
