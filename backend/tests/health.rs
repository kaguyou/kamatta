//! 入口から 1 本通す統合テスト: GET /health が 200 と JSON を返す。
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use kamatta_backend::entry::router;
use tower::ServiceExt;

#[tokio::test]
async fn get_health_は_200_と_ok_を返す() {
    let app = router();
    let res = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).expect("request"))
        .await
        .expect("response");
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(v["status"], "ok");
}
