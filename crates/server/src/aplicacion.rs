use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use chile_core::consultas::Consultas;
use chile_core::indicadores::FuenteIndicadores;
use chile_mcp::router_mcp;
use chile_rest::{router_publico, router_rest};
use tokio_util::sync::CancellationToken;

use crate::acceso::{Acceso, proteger};

#[derive(Debug, Clone)]
pub struct ConfiguracionHttp {
    pub direccion: SocketAddr,
    pub hosts_permitidos: Vec<String>,
    pub token: String,
    pub limite_por_minuto: u32,
}

pub fn armar<F: FuenteIndicadores + Send + 'static>(
    consultas: Arc<Consultas<F>>,
    configuracion: &ConfiguracionHttp,
    cancelacion: CancellationToken,
) -> Router {
    let protegido = router_mcp(
        Arc::clone(&consultas),
        configuracion.hosts_permitidos.clone(),
        cancelacion,
    )
    .merge(router_rest(consultas));
    let acceso = Acceso::nuevo(configuracion.token.clone(), configuracion.limite_por_minuto);

    proteger(protegido, acceso).merge(router_publico())
}

#[cfg(test)]
mod pruebas {
    use chile_core::indicadores::{ErrorIndicador, Indicador, Lectura};
    use chrono::NaiveDate;
    use reqwest::StatusCode;
    use tokio::net::TcpListener;

    use super::*;

    const TOKEN: &str = "token-de-prueba-0123456789";

    struct SinFuente;

    impl FuenteIndicadores for SinFuente {
        async fn leer(
            &self,
            _indicador: Indicador,
            _fecha: Option<NaiveDate>,
            _hoy: NaiveDate,
        ) -> Result<Lectura, ErrorIndicador> {
            Err(ErrorIndicador::FuenteNoDisponible("de prueba".to_string()))
        }
    }

    async fn levantar(limite_por_minuto: u32) -> String {
        let escucha = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let direccion = escucha.local_addr().unwrap();
        let configuracion = ConfiguracionHttp {
            direccion,
            hosts_permitidos: vec!["127.0.0.1".to_string()],
            token: TOKEN.to_string(),
            limite_por_minuto,
        };
        let router = armar(
            Arc::new(Consultas::nuevas(SinFuente)),
            &configuracion,
            CancellationToken::new(),
        );
        tokio::spawn(async move { axum::serve(escucha, router).await });

        format!("http://{direccion}")
    }

    async fn pedir(url: String, autorizacion: Option<&str>) -> reqwest::Response {
        let mut peticion = reqwest::Client::new().get(url);
        if let Some(autorizacion) = autorizacion {
            peticion = peticion.header("Authorization", autorizacion);
        }
        peticion.send().await.unwrap()
    }

    fn bearer() -> String {
        format!("Bearer {TOKEN}")
    }

    #[tokio::test]
    async fn salud_y_openapi_no_piden_token() {
        let base = levantar(100).await;
        for ruta in ["/health", "/openapi.json"] {
            let respuesta = pedir(format!("{base}{ruta}"), None).await;
            assert_eq!(respuesta.status(), StatusCode::OK, "{ruta}");
        }
    }

    #[tokio::test]
    async fn mcp_rest_y_metricas_sin_token_responden_401() {
        let base = levantar(100).await;
        for ruta in ["/mcp", "/v1/rut/validar?rut=12345678-5", "/metrics"] {
            for autorizacion in [None, Some("Bearer otro-token-distinto"), Some(TOKEN)] {
                let respuesta = pedir(format!("{base}{ruta}"), autorizacion).await;
                assert_eq!(respuesta.status(), StatusCode::UNAUTHORIZED, "{ruta}");
            }
        }
    }

    #[tokio::test]
    async fn con_token_rest_responde_y_las_metricas_lo_cuentan() {
        let base = levantar(100).await;
        let url = format!("{base}/v1/rut/validar?rut=12345678-5");
        assert_eq!(pedir(url, Some(&bearer())).await.status(), StatusCode::OK);

        let metricas = pedir(format!("{base}/metrics"), Some(&bearer()))
            .await
            .text()
            .await
            .unwrap();
        assert!(metricas.contains(r#"herramienta="validar_rut",resultado="ok"} 1"#));
    }

    #[tokio::test]
    async fn sobre_el_limite_responde_429_sin_afectar_salud() {
        let base = levantar(2).await;
        let url = format!("{base}/v1/rut/validar?rut=12345678-5");
        for _ in 0..2 {
            let respuesta = pedir(url.clone(), Some(&bearer())).await;
            assert_eq!(respuesta.status(), StatusCode::OK);
        }

        let respuesta = pedir(url, Some(&bearer())).await;
        assert_eq!(respuesta.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(respuesta.headers().contains_key("retry-after"));
        let salud = pedir(format!("{base}/health"), None).await;
        assert_eq!(salud.status(), StatusCode::OK);
    }
}
