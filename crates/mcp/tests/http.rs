use std::sync::Arc;

use chile_core::indicadores::{ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Observacion};
use chile_mcp::{ConfiguracionHttp, router_http, servir_http};
use chrono::{DateTime, NaiveDate};
use reqwest::StatusCode;
use rmcp::ServiceExt;
use rmcp::model::CallToolRequestParams;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rust_decimal::Decimal;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

const TOKEN: &str = "token-de-prueba-0123456789";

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
    let configuracion = ConfiguracionHttp {
        direccion: escucha.local_addr().unwrap(),
        hosts_permitidos: vec!["127.0.0.1".to_string()],
        token: TOKEN.to_string(),
    };
    let router = router_http(Arc::new(FuenteFija), &configuracion, cancelacion.clone());
    tokio::spawn(servir_http(escucha, router, cancelacion.clone()));

    (url, cancelacion)
}

const INICIO: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"prueba","version":"0"}}}"#;

async fn publicar(url: &str, autorizacion: Option<&str>, host: Option<&str>) -> StatusCode {
    let mut peticion = reqwest::Client::new()
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .body(INICIO);
    if let Some(autorizacion) = autorizacion {
        peticion = peticion.header("Authorization", autorizacion);
    }
    if let Some(host) = host {
        peticion = peticion.header("Host", host);
    }

    peticion.send().await.unwrap().status()
}

#[tokio::test]
async fn sin_token_responde_401() {
    let (url, cancelacion) = levantar().await;
    assert_eq!(publicar(&url, None, None).await, StatusCode::UNAUTHORIZED);
    cancelacion.cancel();
}

#[tokio::test]
async fn con_token_incorrecto_responde_401() {
    let (url, cancelacion) = levantar().await;
    for autorizacion in ["Bearer otro-token-distinto", "Basic abc", TOKEN] {
        assert_eq!(
            publicar(&url, Some(autorizacion), None).await,
            StatusCode::UNAUTHORIZED,
            "{autorizacion}"
        );
    }
    cancelacion.cancel();
}

#[tokio::test]
async fn con_token_correcto_acepta_la_peticion() {
    let (url, cancelacion) = levantar().await;
    let estado = publicar(&url, Some(&format!("Bearer {TOKEN}")), None).await;
    assert!(estado.is_success(), "{estado}");
    cancelacion.cancel();
}

#[tokio::test]
async fn rechaza_un_host_no_permitido() {
    let (url, cancelacion) = levantar().await;
    let estado = publicar(
        &url,
        Some(&format!("Bearer {TOKEN}")),
        Some("intruso.example"),
    )
    .await;
    assert_eq!(estado, StatusCode::FORBIDDEN);
    cancelacion.cancel();
}

#[tokio::test]
async fn un_cliente_mcp_llama_una_herramienta_por_http() {
    let (url, cancelacion) = levantar().await;
    let transporte = StreamableHttpClientTransport::from_config(
        StreamableHttpClientTransportConfig::with_uri(url).auth_header(TOKEN),
    );
    let cliente = ().serve(transporte).await.unwrap();

    let herramientas = cliente.list_all_tools().await.unwrap();
    assert_eq!(herramientas.len(), 9);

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
