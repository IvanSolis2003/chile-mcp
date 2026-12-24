use rust_decimal::{Decimal, RoundingStrategy};
use thiserror::Error;

use crate::desglose::Paso;
use crate::feriados::ErrorFeriado;
use crate::indicadores::ErrorIndicador;
use crate::normativa::ErrorNormativa;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCalculo {
    #[error("parámetro no válido: {0}")]
    ParametroInvalido(String),
    #[error(
        "el IPC de {mes} aún no está publicado; el último mes disponible es {ultimo_disponible}"
    )]
    IpcNoPublicado {
        mes: String,
        ultimo_disponible: String,
    },
    #[error(transparent)]
    Normativa(#[from] ErrorNormativa),
    #[error(transparent)]
    Fuente(#[from] ErrorIndicador),
    #[error(transparent)]
    Feriado(#[from] ErrorFeriado),
}

impl ErrorCalculo {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::ParametroInvalido(_) => "PARAMETRO_INVALIDO",
            Self::IpcNoPublicado { .. } => "IPC_NO_PUBLICADO",
            Self::Normativa(error) => error.codigo(),
            Self::Fuente(error) => error.codigo(),
            Self::Feriado(error) => error.codigo(),
        }
    }
}

pub(crate) fn a_pesos(valor: Decimal) -> Decimal {
    valor.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

pub(crate) fn demasiado_grande() -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido("el monto es demasiado grande para calcular".to_string())
}

pub(crate) fn paso_en(concepto: &str, formula: &str, valor: Decimal, unidad: &str) -> Paso {
    Paso {
        concepto: concepto.to_string(),
        formula: formula.to_string(),
        valor,
        unidad: unidad.to_string(),
    }
}

pub(crate) fn paso(concepto: &str, formula: &str, valor: Decimal) -> Paso {
    paso_en(concepto, formula, valor, "clp")
}

pub(crate) fn exigir_pesos_enteros(monto: Decimal, nombre: &str) -> Result<Decimal, ErrorCalculo> {
    if monto <= Decimal::ZERO {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "el {nombre} debe ser mayor que cero"
        )));
    }
    if !monto.fract().is_zero() {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "el {nombre} debe venir en pesos enteros, sin decimales"
        )));
    }
    Ok(monto.normalize())
}
