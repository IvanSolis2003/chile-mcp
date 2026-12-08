use std::path::Path;
use std::str::FromStr;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chile_core::indicadores::{Indicador, Observacion};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Params};
use rust_decimal::Decimal;

#[derive(Debug, thiserror::Error)]
pub enum ErrorRespaldo {
    #[error("no se pudo usar el archivo de respaldo: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub(crate) struct Guardado {
    pub observacion: Observacion,
    pub fuente: String,
    pub dato_en: DateTime<Utc>,
}

pub struct Respaldo {
    conexion: Mutex<Connection>,
}

impl Respaldo {
    pub fn abrir(ruta: impl AsRef<Path>) -> Result<Self, ErrorRespaldo> {
        Self::preparar(Connection::open(ruta)?)
    }

    pub fn en_memoria() -> Result<Self, ErrorRespaldo> {
        Self::preparar(Connection::open_in_memory()?)
    }

    fn preparar(conexion: Connection) -> Result<Self, ErrorRespaldo> {
        conexion.execute_batch(
            "CREATE TABLE IF NOT EXISTS indicadores (
                indicador TEXT NOT NULL,
                fecha_pedida TEXT NOT NULL,
                fecha_vigencia TEXT NOT NULL,
                valor TEXT NOT NULL,
                fuente TEXT NOT NULL,
                dato_en TEXT NOT NULL,
                PRIMARY KEY (indicador, fecha_pedida)
            )",
        )?;
        Ok(Self {
            conexion: Mutex::new(conexion),
        })
    }

    fn conexion(&self) -> MutexGuard<'_, Connection> {
        self.conexion.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn guardar(
        &self,
        indicador: Indicador,
        pedida: NaiveDate,
        guardado: &Guardado,
    ) -> Result<(), ErrorRespaldo> {
        self.conexion().execute(
            "INSERT OR REPLACE INTO indicadores VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                indicador.codigo(),
                pedida.to_string(),
                guardado.observacion.fecha.to_string(),
                guardado.observacion.valor.to_string(),
                &guardado.fuente,
                guardado.dato_en.to_rfc3339(),
            ),
        )?;
        Ok(())
    }

    pub(crate) fn por_fecha(
        &self,
        indicador: Indicador,
        pedida: NaiveDate,
    ) -> Result<Option<Guardado>, ErrorRespaldo> {
        let vigencia = if indicador.es_mensual() {
            pedida.with_day(1).unwrap_or(pedida)
        } else {
            pedida
        };
        self.buscar(
            "SELECT fecha_vigencia, valor, fuente, dato_en FROM indicadores
             WHERE indicador = ?1 AND (fecha_pedida = ?2 OR fecha_vigencia = ?3)
             ORDER BY fecha_vigencia DESC, dato_en DESC LIMIT 1",
            (indicador.codigo(), pedida.to_string(), vigencia.to_string()),
        )
    }

    pub(crate) fn ultimo(
        &self,
        indicador: Indicador,
        hasta: NaiveDate,
    ) -> Result<Option<Guardado>, ErrorRespaldo> {
        self.buscar(
            "SELECT fecha_vigencia, valor, fuente, dato_en FROM indicadores
             WHERE indicador = ?1 AND fecha_vigencia <= ?2
             ORDER BY fecha_vigencia DESC, dato_en DESC LIMIT 1",
            (indicador.codigo(), hasta.to_string()),
        )
    }

    fn buscar(
        &self,
        consulta: &str,
        parametros: impl Params,
    ) -> Result<Option<Guardado>, ErrorRespaldo> {
        let guardado = self
            .conexion()
            .query_row(consulta, parametros, |fila| {
                Ok(Guardado {
                    observacion: Observacion {
                        fecha: leer(fila, 0)?,
                        valor: leer::<Decimal>(fila, 1)?,
                    },
                    fuente: fila.get(2)?,
                    dato_en: leer(fila, 3)?,
                })
            })
            .optional()?;
        Ok(guardado)
    }
}

fn leer<T>(fila: &rusqlite::Row<'_>, columna: usize) -> rusqlite::Result<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fila.get::<_, String>(columna)?.parse().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            columna,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
