// sqlx::migrate!(src/infra/db.rs)はコンパイル時に migrations/ を埋め込む。
// ファイルを足しただけでは cargo が作り直さないので、migrations/ を見張らせる。
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
