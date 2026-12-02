//! kamatta API サーバの起動点。配線は entry に置き、ここは呼ぶだけ。
use kamatta_backend::entry;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    entry::run().await
}
