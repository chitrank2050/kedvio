//! Isolated official-SDK initialization and transport-cost probe.
use rmcp::{ServerHandler, ServiceExt};
struct Probe;
impl ServerHandler for Probe {}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let transport = rmcp::transport::async_rw::AsyncRwTransport::new_server(
        tokio::io::stdin(),
        tokio::io::stdout(),
    )
    .with_max_line_length(65536);
    let service = Probe.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}
