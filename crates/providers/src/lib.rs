mod banco_central;
mod cache;
mod respaldo;

use std::future::Future;

use chile_core::indicadores::{Indicador, Observacion};
use chrono::NaiveDate;

pub use banco_central::{BancoCentral, ConfiguracionBde};
pub use cache::ConCache;
pub use respaldo::{ErrorRespaldo, Respaldo};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorProveedor {
    #[error("falta la variable BDE_TOKEN")]
    SinCredenciales,
    #[error("se agotó el tiempo de espera")]
    TiempoAgotado,
    #[error("no se pudo conectar")]
    Conexion,
    #[error("respondió con el estado HTTP {0}")]
    Estado(u16),
    #[error("la respuesta no tiene el formato esperado")]
    Formato,
    #[error("rechazó la consulta (código {codigo}): {descripcion}")]
    Rechazo { codigo: i64, descripcion: String },
}

impl ErrorProveedor {
    pub fn es_transitorio(&self) -> bool {
        match self {
            Self::TiempoAgotado | Self::Conexion => true,
            Self::Estado(estado) => *estado == 429 || *estado >= 500,
            Self::SinCredenciales | Self::Formato | Self::Rechazo { .. } => false,
        }
    }
}

pub trait Provider: Send + Sync {
    fn nombre(&self) -> &'static str;

    fn observaciones(
        &self,
        indicador: Indicador,
        desde: NaiveDate,
        hasta: NaiveDate,
    ) -> impl Future<Output = Result<Vec<Observacion>, ErrorProveedor>> + Send;
}
