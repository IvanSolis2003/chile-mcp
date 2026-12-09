use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::http::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use chile_core::indicadores::FuenteIndicadores;
use rmcp::ServiceExt;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde_json::json;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::servidor::ServidorChile;

#[derive(Debug, Clone)]
pub struct ConfiguracionHttp {
    pub direccion: SocketAddr,
    pub hosts_permitidos: Vec<String>,
    pub token: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ErrorServidor {
    #[error("falló la red: {0}")]
    Red(#[from] std::io::Error),
    #[error("falló el protocolo MCP: {0}")]
    Mcp(String),
}

fn iguales(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .fold(0u8, |acumulado, (x, y)| acumulado | (x ^ y))
            == 0
}

async fn autenticar(State(token): State<Arc<str>>, peticion: Request, siguiente: Next) -> Response {
    let autorizado = peticion
        .headers()
        .get(AUTHORIZATION)
        .and_then(|valor| valor.to_str().ok())
        .and_then(|valor| valor.strip_prefix("Bearer "))
        .is_some_and(|recibido| iguales(recibido.as_bytes(), token.as_bytes()));

    if autorizado {
        return siguiente.run(peticion).await;
    }

    tracing::warn!("petición rechazada por token ausente o incorrecto");
    (
        StatusCode::UNAUTHORIZED,
        [(WWW_AUTHENTICATE, "Bearer")],
        Json(json!({"codigo": "NO_AUTORIZADO", "mensaje": "falta el token de acceso o no es válido"})),
    )
        .into_response()
}

pub fn router_http<F: FuenteIndicadores + Send + 'static>(
    fuente: Arc<F>,
    configuracion: &ConfiguracionHttp,
    cancelacion: CancellationToken,
) -> Router {
    let servicio = StreamableHttpService::new(
        move || Ok(ServidorChile::nuevo(Arc::clone(&fuente))),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_allowed_hosts(configuracion.hosts_permitidos.clone())
            .with_cancellation_token(cancelacion),
    );

    Router::new()
        .route_service("/mcp", servicio)
        .layer(middleware::from_fn_with_state(
            Arc::<str>::from(configuracion.token.as_str()),
            autenticar,
        ))
}

pub async fn servir_http(
    escucha: TcpListener,
    router: Router,
    cancelacion: CancellationToken,
) -> Result<(), ErrorServidor> {
    axum::serve(escucha, router)
        .with_graceful_shutdown(cancelacion.cancelled_owned())
        .await?;

    Ok(())
}

pub async fn servir_stdio<F: FuenteIndicadores + Send + 'static>(
    fuente: Arc<F>,
) -> Result<(), ErrorServidor> {
    ServidorChile::nuevo(fuente)
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|error| ErrorServidor::Mcp(error.to_string()))?
        .waiting()
        .await
        .map_err(|error| ErrorServidor::Mcp(error.to_string()))?;

    Ok(())
}
