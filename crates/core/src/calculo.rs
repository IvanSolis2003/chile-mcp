use rust_decimal::{Decimal, RoundingStrategy};
use thiserror::Error;

use crate::desglose::Paso;
use crate::normativa::ErrorNormativa;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCalculo {
    #[error("parámetro no válido: {0}")]
    ParametroInvalido(String),
    #[error(transparent)]
    Normativa(#[from] ErrorNormativa),
}

impl ErrorCalculo {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::ParametroInvalido(_) => "PARAMETRO_INVALIDO",
            Self::Normativa(error) => error.codigo(),
        }
    }
}

pub(crate) fn a_pesos(valor: Decimal) -> Decimal {
    valor.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

pub(crate) fn demasiado_grande() -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido("el monto es demasiado grande para calcular".to_string())
}

pub(crate) fn paso(concepto: &str, formula: &str, valor: Decimal) -> Paso {
    Paso {
        concepto: concepto.to_string(),
        formula: formula.to_string(),
        valor,
        unidad: "clp".to_string(),
    }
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
