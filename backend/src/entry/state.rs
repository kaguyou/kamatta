//! ルータ全体の状態。機能ごとの依存(`app::<機能>::<機能>Deps`)をフィールドに足し、
//! `FromRef` でハンドラ・extractor が必要な分だけ取り出す。機能を足すときは、ここに 1 フィールドと 1 つの `FromRef` を足す。
use std::sync::Arc;

use axum::extract::FromRef;

use crate::app::admin_accounts::AdminAccountsDeps;
use crate::app::admin_auth::AdminAuthDeps;
use crate::app::admin_browsing::AdminBrowsingDeps;
use crate::app::admin_events::AdminEventsDeps;
use crate::app::admin_facilities::AdminFacilitiesDeps;
use crate::app::admin_logs::AdminLogsDeps;
use crate::app::admin_permission_requests::AdminPermissionRequestsDeps;
use crate::app::admin_profile::AdminProfileDeps;
use crate::app::admin_reports::AdminReportsDeps;
use crate::app::admin_suspended_users::AdminSuspendedUsersDeps;
use crate::app::auth::AuthDeps;
use crate::app::calendar::CalendarDeps;
use crate::app::campus_map::CampusMapDeps;
use crate::app::dm::DmDeps;
use crate::app::events::EventsDeps;
use crate::app::facility_posts::FacilityPostsDeps;
use crate::app::posts::PostsDeps;
use crate::app::register::RegisterDeps;
use crate::app::schedule_editor::ScheduleEditorDeps;
use crate::app::search::SearchDeps;
use crate::app::settings::SettingsDeps;
use crate::app::social::SocialDeps;
use crate::infra::local_storage::LocalDiskMediaStorage;

/// ローカル開発時(`KAMATTA_DEV_AUTH=1` かつ Supabase 未設定)だけ有効になるメディア保存先(ADR-0069)。
#[derive(Clone, Default)]
pub struct DevMediaStorage(pub Option<Arc<LocalDiskMediaStorage>>);

#[derive(Clone)]
pub struct AppState {
    /// 認証(sd01。`Authenticated`・`AuthenticatedAdmin` もこれを使う)
    pub auth: AuthDeps,
    /// アカウント新規登録(sd02)
    pub register: RegisterDeps,
    /// 設定(sd23)
    pub settings: SettingsDeps,
    /// 管理者ログイン(sd24)
    pub admin_auth: AdminAuthDeps,
    /// ログ閲覧(sd29)
    pub admin_logs: AdminLogsDeps,
    /// 管理者一覧・追加申請・停止申請(sd30・sd31)
    pub admin_accounts: AdminAccountsDeps,
    /// 停止済みアカウント(sd32)
    pub admin_suspended_users: AdminSuspendedUsersDeps,
    /// 権限申請閲覧・承認(sd33)
    pub admin_permission_requests: AdminPermissionRequestsDeps,
    /// 管理者プロフィール・編集・ログアウト(sd34・sd35)
    pub admin_profile: AdminProfileDeps,
    /// 投稿機能(sd03・sd04・sd05・sd10・sd39・sd41)
    pub posts: PostsDeps,
    /// 開発専用ローカルメディア保存先(本番では常に None: ADR-0069)
    pub dev_media_storage: DevMediaStorage,
    /// 学内マップ(sd13)
    pub campus_map: CampusMapDeps,
    /// 施設の投稿(sd14)
    pub facility_posts: FacilityPostsDeps,
    /// 学内マップ(施設状況)(sd37)
    pub admin_facilities: AdminFacilitiesDeps,
    /// 交流機能(sd19・20・21・22・16・06)
    pub social: SocialDeps,
    /// イベント機能(sd07・sd08・sd09・sd40・sd42)
    pub events: EventsDeps,
    /// 検索(sd15)
    pub search: SearchDeps,
    /// ダイレクトメッセージ(sd17・sd18)
    pub dm: DmDeps,
    /// カレンダー(sd11)
    pub calendar: CalendarDeps,
    /// 予定の追加・編集(sd12)
    pub schedule_editor: ScheduleEditorDeps,
    /// 通報対象閲覧・通報詳細(sd25・sd26)
    pub admin_reports: AdminReportsDeps,
    /// 管理者検索・管理者タイムライン(sd27・sd28)
    pub admin_browsing: AdminBrowsingDeps,
    /// イベント画面・イベントカレンダー(管理者・読み取り専用)(sd36・sd38)
    pub admin_events: AdminEventsDeps,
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

impl FromRef<AppState> for AdminAuthDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_auth.clone()
    }
}

impl FromRef<AppState> for AdminLogsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_logs.clone()
    }
}

impl FromRef<AppState> for AdminAccountsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_accounts.clone()
    }
}

impl FromRef<AppState> for AdminSuspendedUsersDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_suspended_users.clone()
    }
}

impl FromRef<AppState> for AdminPermissionRequestsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_permission_requests.clone()
    }
}

impl FromRef<AppState> for AdminProfileDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_profile.clone()
    }
}

impl FromRef<AppState> for PostsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.posts.clone()
    }
}

impl FromRef<AppState> for DevMediaStorage {
    fn from_ref(state: &AppState) -> Self {
        state.dev_media_storage.clone()
    }
}

impl FromRef<AppState> for CampusMapDeps {
    fn from_ref(state: &AppState) -> Self {
        state.campus_map.clone()
    }
}

impl FromRef<AppState> for FacilityPostsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.facility_posts.clone()
    }
}

impl FromRef<AppState> for AdminFacilitiesDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_facilities.clone()
    }
}

impl FromRef<AppState> for EventsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.events.clone()
    }
}

impl FromRef<AppState> for SearchDeps {
    fn from_ref(state: &AppState) -> Self {
        state.search.clone()
    }
}

impl FromRef<AppState> for DmDeps {
    fn from_ref(state: &AppState) -> Self {
        state.dm.clone()
    }
}

impl FromRef<AppState> for AdminReportsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_reports.clone()
    }
}

impl FromRef<AppState> for AdminBrowsingDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_browsing.clone()
    }
}

impl FromRef<AppState> for AdminEventsDeps {
    fn from_ref(state: &AppState) -> Self {
        state.admin_events.clone()
    }
}

impl FromRef<AppState> for CalendarDeps {
    fn from_ref(state: &AppState) -> Self {
        state.calendar.clone()
    }
}

impl FromRef<AppState> for ScheduleEditorDeps {
    fn from_ref(state: &AppState) -> Self {
        state.schedule_editor.clone()
    }
}

impl FromRef<AppState> for SocialDeps {
    fn from_ref(state: &AppState) -> Self {
        state.social.clone()
    }
}
