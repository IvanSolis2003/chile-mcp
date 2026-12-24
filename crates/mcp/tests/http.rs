use std::sync::Arc;

use chile_core::consultas::Consultas;
use chile_core::indicadores::{ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Observacion};
use chile_mcp::router_mcp;
use chrono::{DateTime, NaiveDate};
use reqwest::StatusCode;
use rmcp::ServiceExt;
use rmcp::model::CallToolRequestParams;
use rmcp::transport::StreamableHttpClientTransport;
use rust_decimal::Decimal;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

struct FuenteFija;

impl FuenteIndicadores for FuenteFija {
    async fn leer(
        &self,
        _indicador: Indicador,
        fecha: Option<NaiveDate>,
        hoy: NaiveDate,
    ) -> Result<Lectura, ErrorIndicador> {
        Ok(Lectura {
            observacion: Observacion {
                fecha: fecha.unwrap_or(hoy),
                valor: Decimal::new(900, 0),
            },
            fuente: "fija".to_string(),
            dato_en: DateTime::UNIX_EPOCH,
            dato_en_cache: false,
            aviso: None,
        })
    }
}

async fn levantar() -> (String, CancellationToken) {
    let escucha = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/mcp", escucha.local_addr().unwrap());
    let cancelacion = CancellationToken::new();
    let router = router_mcp(
        Arc::new(Consultas::nuevas(FuenteFija)),
        vec!["127.0.0.1".to_string()],
        cancelacion.clone(),
    );
    tokio::spawn(async move { axum::serve(escucha, router).await });

    (url, cancelacion)
}

const INICIO: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"prueba","version":"0"}}}"#;

#[tokio::test]
async fn rechaza_un_host_no_permitido() {
    let (url, cancelacion) = levantar().await;
    let respuesta = reqwest::Client::new()
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("Host", "intruso.example")
        .body(INICIO)
        .send()
        .await
        .unwrap();
    assert_eq!(respuesta.status(), StatusCode::FORBIDDEN);
    cancelacion.cancel();
}

#[tokio::test]
async fn un_cliente_mcp_llama_una_herramienta_por_http() {
    let (url, cancelacion) = levantar().await;
    let transporte = StreamableHttpClientTransport::from_uri(url);
    let cliente = ().serve(transporte).await.unwrap();
    let herramientas = cliente.list_all_tools().await.unwrap();
    assert_eq!(herramientas.len(), 14);

    let resultado = cliente
        .call_tool(
            CallToolRequestParams::new("obtener_indicador").with_arguments(
                serde_json::json!({"indicador": "dolar"})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        )
        .await
        .unwrap();
    assert_eq!(resultado.is_error, Some(false));
    assert_eq!(resultado.structured_content.unwrap()["valor"], "900");

    cancelacion.cancel();
}
