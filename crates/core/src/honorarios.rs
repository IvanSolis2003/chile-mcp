use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

use crate::desglose::{Desglose, ParametroUsado, Paso};
use crate::normativa::{ErrorNormativa, Tema, parametro_vigente};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoMonto {
    Bruto,
    Liquido,
}

impl FromStr for TipoMonto {
    type Err = ErrorHonorarios;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim().to_lowercase().as_str() {
            "bruto" => Ok(Self::Bruto),
            "liquido" | "líquido" => Ok(Self::Liquido),
            _ => Err(ErrorHonorarios::ParametroInvalido(format!(
                "tipo de monto desconocido '{texto}', usa bruto o liquido"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorHonorarios {
    #[error("parámetro no válido: {0}")]
    ParametroInvalido(String),
    #[error(transparent)]
    Normativa(#[from] ErrorNormativa),
}

impl ErrorHonorarios {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::ParametroInvalido(_) => "PARAMETRO_INVALIDO",
            Self::Normativa(error) => error.codigo(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoHonorarios {
    pub fecha_emision: NaiveDate,
    pub tipo_monto: TipoMonto,
    pub bruto: Decimal,
    pub retencion: Decimal,
    pub liquido: Decimal,
    pub tasa: Decimal,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn a_pesos(valor: Decimal) -> Decimal {
    valor.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

fn demasiado_grande() -> ErrorHonorarios {
    ErrorHonorarios::ParametroInvalido("el monto es demasiado grande para calcular".to_string())
}

fn paso(concepto: &str, formula: &str, valor: Decimal) -> Paso {
    Paso {
        concepto: concepto.to_string(),
        formula: formula.to_string(),
        valor,
        unidad: "clp".to_string(),
    }
}

pub fn calcular_honorarios(
    monto: Decimal,
    tipo_monto: TipoMonto,
    fecha_emision: NaiveDate,
    ahora: DateTime<Utc>,
) -> Result<CalculoHonorarios, ErrorHonorarios> {
    if monto <= Decimal::ZERO {
        return Err(ErrorHonorarios::ParametroInvalido(
            "el monto debe ser mayor que cero".to_string(),
        ));
    }
    if !monto.fract().is_zero() {
        return Err(ErrorHonorarios::ParametroInvalido(
            "el monto debe venir en pesos enteros, sin decimales".to_string(),
        ));
    }
    let monto = monto.normalize();

    let parametro = parametro_vigente(Tema::Honorarios, "retencion", fecha_emision)?;
    let tasa = parametro.valor;
    let complemento = Decimal::ONE - tasa;
    if tasa <= Decimal::ZERO || complemento <= Decimal::ZERO {
        return Err(ErrorHonorarios::Normativa(ErrorNormativa::DatosInvalidos(
            "honorarios",
        )));
    }

    let mut supuestos = vec![
        "La tasa de retención es la vigente en la fecha de emisión de la boleta.".to_string(),
        "Los montos se redondean al peso más cercano, como en los ejemplos publicados por el SII; el SII no declara la regla de redondeo.".to_string(),
    ];

    let (bruto, retencion, liquido, pasos) = match tipo_monto {
        TipoMonto::Bruto => {
            let retencion = a_pesos(monto.checked_mul(tasa).ok_or_else(demasiado_grande)?);
            let liquido = monto - retencion;
            let pasos = vec![
                paso("Monto bruto", "monto informado", monto),
                paso("Retención", "bruto × tasa, al peso más cercano", retencion),
                paso("Monto líquido", "bruto − retención", liquido),
            ];
            (monto, retencion, liquido, pasos)
        }
        TipoMonto::Liquido => {
            let bruto = a_pesos(
                monto
                    .checked_div(complemento)
                    .ok_or_else(demasiado_grande)?,
            );
            let retencion = bruto - monto;
            supuestos.push("Al partir del líquido, la retención se obtiene como bruto − líquido y puede diferir en un peso de bruto × tasa redondeado.".to_string());
            let pasos = vec![
                paso("Monto líquido", "monto informado", monto),
                paso(
                    "Monto bruto",
                    "líquido ÷ (1 − tasa), al peso más cercano",
                    bruto,
                ),
                paso("Retención", "bruto − líquido", retencion),
            ];
            (bruto, retencion, monto, pasos)
        }
    };

    Ok(CalculoHonorarios {
        fecha_emision,
        tipo_monto,
        bruto,
        retencion,
        liquido,
        tasa,
        desglose: Desglose {
            pasos,
            parametros_usados: vec![ParametroUsado::de(Tema::Honorarios, parametro)],
            supuestos,
        },
        fuente: parametro.fuente_url.clone(),
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().expect("fecha de prueba válida")
    }

    fn pesos(valor: i64) -> Decimal {
        Decimal::from(valor)
    }

    fn calcular(
        monto: i64,
        tipo: TipoMonto,
        emision: &str,
    ) -> Result<CalculoHonorarios, ErrorHonorarios> {
        calcular_honorarios(pesos(monto), tipo, fecha(emision), Utc::now())
    }

    #[test]
    fn bruto_800000_en_2026_retiene_122000() {
        let calculo = calcular(800_000, TipoMonto::Bruto, "2026-06-15").expect("calcula");
        assert_eq!(calculo.bruto, pesos(800_000));
        assert_eq!(calculo.retencion, pesos(122_000));
        assert_eq!(calculo.liquido, pesos(678_000));
        assert_eq!(calculo.tasa, "0.1525".parse::<Decimal>().expect("decimal"));
    }

    #[test]
    fn bruto_800000_en_2027_retiene_128000() {
        let calculo = calcular(800_000, TipoMonto::Bruto, "2027-06-15").expect("calcula");
        assert_eq!(calculo.retencion, pesos(128_000));
        assert_eq!(calculo.liquido, pesos(672_000));
    }

    #[test]
    fn liquido_800000_en_2027_da_bruto_952381() {
        let calculo = calcular(800_000, TipoMonto::Liquido, "2027-06-15").expect("calcula");
        assert_eq!(calculo.bruto, pesos(952_381));
        assert_eq!(calculo.retencion, pesos(152_381));
        assert_eq!(calculo.liquido, pesos(800_000));
    }

    #[test]
    fn el_cambio_de_tasa_ocurre_el_primero_de_enero() {
        let antes = calcular(800_000, TipoMonto::Bruto, "2026-12-31").expect("calcula");
        let despues = calcular(800_000, TipoMonto::Bruto, "2027-01-01").expect("calcula");
        assert_eq!(antes.tasa, "0.1525".parse::<Decimal>().expect("decimal"));
        assert_eq!(despues.tasa, "0.16".parse::<Decimal>().expect("decimal"));
    }

    #[test]
    fn redondea_al_peso_como_los_ejemplos_del_sii() {
        let primero = calcular(555_555, TipoMonto::Bruto, "2026-03-01").expect("calcula");
        assert_eq!(primero.retencion, pesos(84_722));
        assert_eq!(primero.liquido, pesos(470_833));
        let segundo = calcular(1_666_666, TipoMonto::Bruto, "2026-03-01").expect("calcula");
        assert_eq!(segundo.retencion, pesos(254_167));
        assert_eq!(segundo.liquido, pesos(1_412_499));
        let de_2025 = calcular(555_555, TipoMonto::Bruto, "2025-03-01").expect("calcula");
        assert_eq!(de_2025.retencion, pesos(80_555));
        assert_eq!(de_2025.liquido, pesos(475_000));
    }

    #[test]
    fn el_bruto_menos_la_retencion_siempre_da_el_liquido() {
        for monto in [1, 7, 999, 150_001, 800_000, 12_345_678] {
            for tipo in [TipoMonto::Bruto, TipoMonto::Liquido] {
                let calculo = calcular(monto, tipo, "2027-02-01").expect("calcula");
                assert_eq!(calculo.bruto - calculo.retencion, calculo.liquido);
            }
        }
    }

    #[test]
    fn el_desglose_trae_pasos_parametro_y_supuestos() {
        let calculo = calcular(800_000, TipoMonto::Bruto, "2026-06-15").expect("calcula");
        assert_eq!(calculo.desglose.pasos.len(), 3);
        assert_eq!(calculo.desglose.pasos[1].valor, pesos(122_000));
        assert_eq!(
            calculo.desglose.parametros_usados[0].nombre,
            "honorarios.retencion"
        );
        assert!(!calculo.desglose.supuestos.is_empty());
        assert!(calculo.fuente.starts_with("https://"));
    }

    #[test]
    fn el_monto_cero_o_negativo_es_un_error() {
        for monto in [0, -1, -800_000] {
            let error = calcular(monto, TipoMonto::Bruto, "2026-06-15").expect_err("falla");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
        }
    }

    #[test]
    fn el_monto_con_decimales_es_un_error() {
        let error = calcular_honorarios(
            "800000.5".parse().expect("decimal"),
            TipoMonto::Bruto,
            fecha("2026-06-15"),
            Utc::now(),
        )
        .expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }

    #[test]
    fn un_monto_enorme_falla_sin_desbordar() {
        let error = calcular_honorarios(
            Decimal::MAX,
            TipoMonto::Liquido,
            fecha("2026-06-15"),
            Utc::now(),
        )
        .expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }

    #[test]
    fn sin_tasa_para_la_fecha_no_estima_ni_usa_la_ultima() {
        let error = calcular(800_000, TipoMonto::Bruto, "2024-12-31").expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_NO_VIGENTE");
        assert!(error.to_string().contains("honorarios.retencion"));
    }

    #[test]
    fn el_tipo_de_monto_se_lee_con_o_sin_tilde() {
        assert_eq!("bruto".parse::<TipoMonto>(), Ok(TipoMonto::Bruto));
        assert_eq!(" Líquido ".parse::<TipoMonto>(), Ok(TipoMonto::Liquido));
        assert_eq!(
            "neto".parse::<TipoMonto>().expect_err("falla").codigo(),
            "PARAMETRO_INVALIDO"
        );
    }
}
