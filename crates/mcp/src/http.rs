use std::sync::Arc;

use axum::Router;
use chile_core::consultas::Consultas;
use chile_core::indicadores::FuenteIndicadores;
use rmcp::ServiceExt;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio_util::sync::CancellationToken;

use crate::servidor::ServidorChile;

#[derive(Debug, thiserror::Error)]
pub enum ErrorServidor {
    #[error("falló el protocolo MCP: {0}")]
    Mcp(String),
}

pub fn router_mcp<F: FuenteIndicadores + Send + 'static>(
    consultas: Arc<Consultas<F>>,
    hosts_permitidos: Vec<String>,
    cancelacion: CancellationToken,
) -> Router {
    let servicio = StreamableHttpService::new(
        move || Ok(ServidorChile::nuevo(Arc::clone(&consultas))),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_allowed_hosts(hosts_permitidos)
            .with_cancellation_token(cancelacion),
    );

    Router::new().route_service("/mcp", servicio)
}

pub async fn servir_stdio<F: FuenteIndicadores + Send + 'static>(
    consultas: Arc<Consultas<F>>,
) -> Result<(), ErrorServidor> {
    ServidorChile::nuevo(consultas)
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|error| ErrorServidor::Mcp(error.to_string()))?
        .waiting()
        .await
        .map_err(|error| ErrorServidor::Mcp(error.to_string()))?;

    Ok(())
}
