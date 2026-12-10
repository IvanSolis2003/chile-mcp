use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::http::header::{AUTHORIZATION, RETRY_AFTER, WWW_AUTHENTICATE};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use serde_json::json;

const VENTANA: Duration = Duration::from_secs(60);

pub struct Acceso {
    token: String,
    limite: u32,
    ventana: Mutex<Option<(Instant, u32)>>,
}

fn iguales(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .fold(0u8, |acumulado, (x, y)| acumulado | (x ^ y))
            == 0
}

impl Acceso {
    pub fn nuevo(token: String, limite: u32) -> Self {
        Self {
            token,
            limite,
            ventana: Mutex::default(),
        }
    }

    fn consumir(&self, ahora: Instant) -> Result<(), Duration> {
        let mut ventana = self.ventana.lock().unwrap_or_else(PoisonError::into_inner);
        let (inicio, usadas) = match *ventana {
            Some((inicio, usadas)) if ahora.duration_since(inicio) < VENTANA => (inicio, usadas),
            _ => (ahora, 0),
        };
        if usadas >= self.limite {
            return Err(VENTANA.saturating_sub(ahora.duration_since(inicio)));
        }
        *ventana = Some((inicio, usadas + 1));
        Ok(())
    }
}

async fn controlar(
    State(acceso): State<Arc<Acceso>>,
    peticion: Request,
    siguiente: Next,
) -> Response {
    let autorizado = peticion
        .headers()
        .get(AUTHORIZATION)
        .and_then(|valor| valor.to_str().ok())
        .and_then(|valor| valor.strip_prefix("Bearer "))
        .is_some_and(|recibido| iguales(recibido.as_bytes(), acceso.token.as_bytes()));

    if !autorizado {
        tracing::warn!("petición rechazada por token ausente o incorrecto");
        return (
            StatusCode::UNAUTHORIZED,
            [(WWW_AUTHENTICATE, "Bearer")],
            Json(json!({"codigo": "NO_AUTORIZADO", "mensaje": "falta el token de acceso o no es válido"})),
        )
            .into_response();
    }

    if let Err(espera) = acceso.consumir(Instant::now()) {
        tracing::warn!("petición rechazada por superar el límite por minuto");
        let segundos = espera.as_secs().max(1);
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [(RETRY_AFTER, segundos.to_string())],
            Json(json!({"codigo": "LIMITE_EXCEDIDO", "mensaje": format!("se superó el límite de solicitudes; reintenta en {segundos} segundos")})),
        )
            .into_response();
    }

    siguiente.run(peticion).await
}

pub fn proteger(router: Router, acceso: Acceso) -> Router {
    router.route_layer(middleware::from_fn_with_state(Arc::new(acceso), controlar))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corta_al_llegar_al_limite_y_se_recupera_al_minuto() {
        let acceso = Acceso::nuevo("token".to_string(), 2);
        let inicio = Instant::now();

        assert!(acceso.consumir(inicio).is_ok());
        assert!(acceso.consumir(inicio).is_ok());
        assert_eq!(
            acceso.consumir(inicio + Duration::from_secs(20)),
            Err(Duration::from_secs(40))
        );
        assert!(acceso.consumir(inicio + VENTANA).is_ok());
    }
}
