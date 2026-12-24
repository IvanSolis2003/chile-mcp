use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::{
    ErrorCalculo, a_pesos, demasiado_grande, exigir_pesos_enteros, paso, paso_en,
};
use crate::desglose::{Desglose, ParametroUsado};
use crate::entradas;
use crate::normativa::{Tema, parametro_vigente};

const MESES_DEL_ANIO: Decimal = Decimal::from_parts(12, 0, 0, false, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Modalidad {
    Anual,
    MensualReferencia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Periodo {
    Anual {
        remuneraciones: Decimal,
        anio: i32,
    },
    Mensual {
        remuneracion: Decimal,
        fecha: NaiveDate,
    },
}

impl Periodo {
    pub fn desde_texto(
        remuneracion_mensual: Option<&str>,
        fecha: Option<&str>,
        remuneraciones_anuales: Option<&str>,
        anio: Option<i32>,
    ) -> Result<Self, String> {
        match (remuneracion_mensual, fecha, remuneraciones_anuales, anio) {
            (Some(remuneracion), Some(fecha), None, None) => Ok(Self::Mensual {
                remuneracion: entradas::leer_numero(remuneracion, "la remuneración mensual")?,
                fecha: entradas::leer_fecha(fecha)?,
            }),
            (None, None, Some(remuneraciones), Some(anio)) => Ok(Self::Anual {
                remuneraciones: entradas::leer_numero(remuneraciones, "el total de remuneraciones")?,
                anio,
            }),
            _ => Err(
                "indica remuneracion_mensual y fecha, o remuneraciones_anuales y anio, pero no ambos"
                    .to_string(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoGratificacion {
    pub modalidad: Modalidad,
    pub oficial: bool,
    pub base: Decimal,
    pub porcentaje: Decimal,
    pub ingreso_minimo: Decimal,
    pub fecha_ingreso_minimo: NaiveDate,
    pub tope: Decimal,
    pub tope_aplicado: bool,
    pub gratificacion: Decimal,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

pub fn calcular_gratificacion(
    periodo: Periodo,
    ahora: DateTime<Utc>,
) -> Result<CalculoGratificacion, ErrorCalculo> {
    let (modalidad, base, fecha_ingreso_minimo) = match periodo {
        Periodo::Anual {
            remuneraciones,
            anio,
        } => {
            let cierre = NaiveDate::from_ymd_opt(anio, 12, 31).ok_or_else(|| {
                ErrorCalculo::ParametroInvalido(format!("el año {anio} no es válido"))
            })?;
            (
                Modalidad::Anual,
                exigir_pesos_enteros(remuneraciones, "total de remuneraciones anuales")?,
                cierre,
            )
        }
        Periodo::Mensual {
            remuneracion,
            fecha,
        } => (
            Modalidad::MensualReferencia,
            exigir_pesos_enteros(remuneracion, "remuneración mensual")?,
            fecha,
        ),
    };

    let ingreso_minimo =
        parametro_vigente(Tema::IngresoMinimo, "mensual_18_a_65", fecha_ingreso_minimo)?;
    let tope_en_ingresos = parametro_vigente(
        Tema::IngresoMinimo,
        "tope_gratificacion_ingresos_minimos",
        fecha_ingreso_minimo,
    )?;
    let porcentaje = parametro_vigente(
        Tema::IngresoMinimo,
        "porcentaje_gratificacion",
        fecha_ingreso_minimo,
    )?;

    let tope_anual = tope_en_ingresos
        .valor
        .checked_mul(ingreso_minimo.valor)
        .ok_or_else(demasiado_grande)?;
    let tope = match modalidad {
        Modalidad::Anual => tope_anual,
        Modalidad::MensualReferencia => tope_anual
            .checked_div(MESES_DEL_ANIO)
            .ok_or_else(demasiado_grande)?,
    };
    let veinticinco = base
        .checked_mul(porcentaje.valor)
        .ok_or_else(demasiado_grande)?;
    let tope_aplicado = veinticinco > tope;
    let gratificacion = a_pesos(veinticinco.min(tope));

    let (etiqueta_base, etiqueta_tope, formula_tope) = match modalidad {
        Modalidad::Anual => (
            "Remuneraciones devengadas en el año",
            "Tope anual",
            "4,75 × ingreso mínimo vigente al 31 de diciembre",
        ),
        Modalidad::MensualReferencia => (
            "Remuneración mensual",
            "Tope mensual de referencia",
            "4,75 × ingreso mínimo ÷ 12",
        ),
    };
    let mut supuestos = vec![
        "Modalidad del artículo 50 del Código del Trabajo: 25 % de lo devengado, con tope de 4,75 ingresos mínimos mensuales.".to_string(),
        "Se usa el ingreso mínimo de 18 a 65 años y el monto de remuneraciones que se informa; qué conceptos cuentan como remuneración mensual no está verificado en fuente oficial.".to_string(),
        "Los resultados se redondean al peso más cercano; algunas publicaciones truncan el tope mensual en vez de redondearlo, por lo que pueden diferir en un peso.".to_string(),
    ];
    match modalidad {
        Modalidad::Anual => supuestos.push(
            "El ingreso mínimo es el vigente al 31 de diciembre del año, como indica la Dirección del Trabajo.".to_string(),
        ),
        Modalidad::MensualReferencia => {
            supuestos.push("REFERENCIA NO OFICIAL: la Dirección del Trabajo no publica una cuota mensual de la gratificación; el tope mensual es el tope anual dividido en 12, una convención del mercado.".to_string());
            supuestos.push("El ingreso mínimo es el vigente en la fecha indicada; el tope definitivo se mide con el ingreso mínimo al 31 de diciembre y el monto mensual es un anticipo que puede requerir ajuste al cierre del año.".to_string());
        }
    }

    Ok(CalculoGratificacion {
        modalidad,
        oficial: modalidad == Modalidad::Anual,
        base,
        porcentaje: porcentaje.valor,
        ingreso_minimo: ingreso_minimo.valor,
        fecha_ingreso_minimo,
        tope: a_pesos(tope),
        tope_aplicado,
        gratificacion,
        desglose: Desglose {
            pasos: vec![
                paso(etiqueta_base, "monto informado", base),
                paso("25 % de lo devengado", "base × porcentaje", veinticinco),
                paso(etiqueta_tope, formula_tope, tope.round_dp(2)),
                paso_en(
                    "Tope aplicado",
                    "sí si el 25 % supera el tope; no en caso contrario",
                    if tope_aplicado {
                        Decimal::ONE
                    } else {
                        Decimal::ZERO
                    },
                    "1 = sí, 0 = no",
                ),
                paso(
                    "Gratificación",
                    "el menor entre el 25 % y el tope, al peso más cercano",
                    gratificacion,
                ),
            ],
            parametros_usados: vec![
                ParametroUsado::de(Tema::IngresoMinimo, porcentaje),
                ParametroUsado::de(Tema::IngresoMinimo, tope_en_ingresos),
                ParametroUsado::de(Tema::IngresoMinimo, ingreso_minimo),
            ],
            supuestos,
        },
        fuente: tope_en_ingresos.fuente_url.clone(),
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dia(texto: &str) -> NaiveDate {
        texto.parse().expect("fecha de prueba válida")
    }

    fn pesos(valor: i64) -> Decimal {
        Decimal::from(valor)
    }

    fn mensual(remuneracion: i64, fecha: &str) -> Result<CalculoGratificacion, ErrorCalculo> {
        calcular_gratificacion(
            Periodo::Mensual {
                remuneracion: pesos(remuneracion),
                fecha: dia(fecha),
            },
            Utc::now(),
        )
    }

    fn anual(remuneraciones: i64, anio: i32) -> Result<CalculoGratificacion, ErrorCalculo> {
        calcular_gratificacion(
            Periodo::Anual {
                remuneraciones: pesos(remuneraciones),
                anio,
            },
            Utc::now(),
        )
    }

    #[test]
    fn el_tope_anual_con_ingreso_minimo_de_553553_es_2629377() {
        let calculo = anual(12_000_000, 2026).expect("calcula");
        assert_eq!(calculo.tope, pesos(2_629_377));
        assert_eq!(calculo.gratificacion, pesos(2_629_377));
        assert!(calculo.tope_aplicado);
        assert!(calculo.oficial);
        assert_eq!(calculo.modalidad, Modalidad::Anual);
        assert_eq!(calculo.fecha_ingreso_minimo, dia("2026-12-31"));
        assert_eq!(calculo.ingreso_minimo, pesos(553_553));
    }

    #[test]
    fn una_gratificacion_anual_bajo_el_tope_es_el_25_por_ciento() {
        let calculo = anual(8_000_000, 2026).expect("calcula");
        assert_eq!(calculo.gratificacion, pesos(2_000_000));
        assert!(!calculo.tope_aplicado);
    }

    #[test]
    fn el_tope_mensual_es_219115_al_redondear_al_peso() {
        let calculo = mensual(800_000, "2026-06-15").expect("calcula");
        assert_eq!(calculo.tope, pesos(219_115));
    }

    #[test]
    fn remuneracion_mensual_de_800000_da_200000_sin_tope() {
        let calculo = mensual(800_000, "2026-06-15").expect("calcula");
        assert_eq!(calculo.gratificacion, pesos(200_000));
        assert!(!calculo.tope_aplicado);
        assert_eq!(calculo.modalidad, Modalidad::MensualReferencia);
        assert!(!calculo.oficial);
        assert_eq!(calculo.fecha_ingreso_minimo, dia("2026-06-15"));
    }

    #[test]
    fn remuneracion_mensual_de_un_millon_da_219115_con_tope() {
        let calculo = mensual(1_000_000, "2026-06-15").expect("calcula");
        assert_eq!(calculo.gratificacion, pesos(219_115));
        assert!(calculo.tope_aplicado);
    }

    #[test]
    fn el_redondeo_es_al_peso_mas_cercano_y_no_trunca() {
        let con_tope = mensual(876_459, "2026-06-15").expect("calcula");
        assert_eq!(con_tope.gratificacion, pesos(219_115));
        assert!(con_tope.tope_aplicado);
        let sin_tope = mensual(876_458, "2026-06-15").expect("calcula");
        assert_eq!(sin_tope.gratificacion, pesos(219_115));
        assert!(!sin_tope.tope_aplicado);
    }

    #[test]
    fn sin_ingreso_minimo_para_la_fecha_no_calcula() {
        for resultado in [
            mensual(800_000, "2027-03-01"),
            mensual(800_000, "2026-03-01"),
            anual(8_000_000, 2027),
        ] {
            let error = resultado.expect_err("falla");
            assert_eq!(error.codigo(), "PARAMETRO_NO_VIGENTE");
        }
    }

    #[test]
    fn los_montos_invalidos_y_los_anios_imposibles_son_errores() {
        for resultado in [
            mensual(0, "2026-06-15"),
            mensual(-5, "2026-06-15"),
            anual(0, 2026),
            anual(8_000_000, 999_999),
        ] {
            let error = resultado.expect_err("falla");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
        }
        let decimales = calcular_gratificacion(
            Periodo::Mensual {
                remuneracion: "800000.5".parse().expect("decimal"),
                fecha: dia("2026-06-15"),
            },
            Utc::now(),
        )
        .expect_err("falla");
        assert_eq!(decimales.codigo(), "PARAMETRO_INVALIDO");
    }

    #[test]
    fn el_desglose_trae_pasos_parametros_y_la_marca_de_no_oficial() {
        let mensual = mensual(800_000, "2026-06-15").expect("calcula");
        assert_eq!(mensual.desglose.pasos.len(), 5);
        let nombres: Vec<&str> = mensual
            .desglose
            .parametros_usados
            .iter()
            .map(|usado| usado.nombre.as_str())
            .collect();
        assert_eq!(
            nombres,
            [
                "ingreso_minimo.porcentaje_gratificacion",
                "ingreso_minimo.tope_gratificacion_ingresos_minimos",
                "ingreso_minimo.mensual_18_a_65"
            ]
        );
        assert!(
            mensual
                .desglose
                .supuestos
                .iter()
                .any(|supuesto| supuesto.contains("NO OFICIAL"))
        );
        assert!(mensual.fuente.starts_with("https://"));
        let anual = anual(8_000_000, 2026).expect("calcula");
        assert!(
            !anual
                .desglose
                .supuestos
                .iter()
                .any(|supuesto| supuesto.contains("NO OFICIAL"))
        );
    }
}
