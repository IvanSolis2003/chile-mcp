use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::{ErrorCalculo, a_pesos, demasiado_grande, exigir_pesos_enteros, paso};
use crate::desglose::{Desglose, ParametroUsado, Paso};
use crate::normativa::{Tema, parametro_vigente};

const DIAS_DEL_SUELDO: Decimal = Decimal::from_parts(30, 0, 0, false, 0);
const DIAS_DE_CUATRO_SEMANAS: Decimal = Decimal::from_parts(28, 0, 0, false, 0);
const SEMANAS_DEL_MES: Decimal = Decimal::from_parts(4, 0, 0, false, 0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoHoraExtra {
    pub fecha: NaiveDate,
    pub jornada_semanal: Decimal,
    pub horas_extra: Decimal,
    pub recargo: Decimal,
    pub valor_hora_ordinaria: Decimal,
    pub valor_hora_extra: Decimal,
    pub total: Decimal,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn paso_en_horas(concepto: &str, formula: &str, valor: Decimal) -> Paso {
    Paso {
        concepto: concepto.to_string(),
        formula: formula.to_string(),
        valor,
        unidad: "horas".to_string(),
    }
}

pub fn calcular_hora_extra(
    sueldo_mensual: Decimal,
    jornada_semanal: Decimal,
    horas_extra: Decimal,
    fecha: NaiveDate,
    recargo: Option<Decimal>,
    ahora: DateTime<Utc>,
) -> Result<CalculoHoraExtra, ErrorCalculo> {
    let sueldo = exigir_pesos_enteros(sueldo_mensual, "sueldo mensual")?;
    if horas_extra <= Decimal::ZERO {
        return Err(ErrorCalculo::ParametroInvalido(
            "las horas extra deben ser mayores que cero".to_string(),
        ));
    }

    let jornada_maxima = parametro_vigente(Tema::Jornada, "horas_semanales", fecha)?;
    let recargo_minimo = parametro_vigente(Tema::Jornada, "recargo_hora_extra_minimo", fecha)?;
    if jornada_semanal <= Decimal::ZERO || jornada_semanal > jornada_maxima.valor {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "la jornada semanal debe ser mayor que cero y no superar las {} horas vigentes el {fecha}",
            jornada_maxima.valor.normalize()
        )));
    }
    if jornada_semanal != jornada_maxima.valor {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "solo se calcula con la jornada máxima vigente el {fecha} ({} horas): la Dirección del Trabajo no publica el cálculo para otras jornadas",
            jornada_maxima.valor.normalize()
        )));
    }
    let recargo = recargo.unwrap_or(recargo_minimo.valor);
    if recargo < recargo_minimo.valor {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "el recargo no puede ser menor que {} (fracción del valor de la hora)",
            recargo_minimo.valor.normalize()
        )));
    }

    let divisor = DIAS_DEL_SUELDO
        .checked_mul(SEMANAS_DEL_MES)
        .and_then(|semanas| semanas.checked_mul(jornada_semanal))
        .ok_or_else(demasiado_grande)?;
    let hora_ordinaria = sueldo
        .checked_mul(DIAS_DE_CUATRO_SEMANAS)
        .and_then(|mensual| mensual.checked_div(divisor))
        .ok_or_else(demasiado_grande)?;
    let hora_extra = hora_ordinaria
        .checked_mul(Decimal::ONE + recargo)
        .ok_or_else(demasiado_grande)?;
    let total = hora_extra
        .checked_mul(horas_extra)
        .ok_or_else(demasiado_grande)?;

    let pasos = vec![
        paso("Sueldo mensual", "monto informado", sueldo),
        paso_en_horas(
            "Jornada semanal",
            "jornada informada (máxima vigente)",
            jornada_semanal,
        ),
        paso(
            "Valor de la hora ordinaria",
            "sueldo ÷ 30 × 28 ÷ (4 × jornada semanal)",
            hora_ordinaria.round_dp(2),
        ),
        paso(
            "Valor de la hora extra",
            "hora ordinaria × (1 + recargo)",
            hora_extra.round_dp(2),
        ),
        paso_en_horas("Horas extra", "horas informadas", horas_extra),
        paso(
            "Total",
            "hora extra × horas extra, al peso más cercano",
            a_pesos(total),
        ),
    ];

    Ok(CalculoHoraExtra {
        fecha,
        jornada_semanal,
        horas_extra,
        recargo,
        valor_hora_ordinaria: a_pesos(hora_ordinaria),
        valor_hora_extra: a_pesos(hora_extra),
        total: a_pesos(total),
        desglose: Desglose {
            pasos,
            parametros_usados: vec![
                ParametroUsado::de(Tema::Jornada, jornada_maxima),
                ParametroUsado::de(Tema::Jornada, recargo_minimo),
            ],
            supuestos: vec![
                "Sueldo mensual con jornada ordinaria completa; el valor de la hora sale de dividir el sueldo en 30, multiplicar por 28 y dividir por cuatro veces la jornada semanal.".to_string(),
                "Los pasos muestran dos decimales; el cálculo conserva todos y solo redondea los resultados finales al peso más cercano.".to_string(),
                "El total se calcula con el valor exacto de la hora extra, no con el valor ya redondeado.".to_string(),
                format!("Recargo aplicado: {} (fracción del valor de la hora ordinaria).", recargo.normalize()),
            ],
        },
        fuente: jornada_maxima.fuente_url.clone(),
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().expect("fecha de prueba válida")
    }

    fn decimal(texto: &str) -> Decimal {
        texto.parse().expect("decimal de prueba válido")
    }

    fn calcular(
        sueldo: &str,
        jornada: &str,
        horas: &str,
        dia: &str,
        recargo: Option<&str>,
    ) -> Result<CalculoHoraExtra, ErrorCalculo> {
        calcular_hora_extra(
            decimal(sueldo),
            decimal(jornada),
            decimal(horas),
            fecha(dia),
            recargo.map(decimal),
            Utc::now(),
        )
    }

    #[test]
    fn sueldo_800000_con_42_horas_da_hora_ordinaria_4444_y_extra_6667() {
        let calculo = calcular("800000", "42", "1", "2026-06-15", None).expect("calcula");
        assert_eq!(calculo.valor_hora_ordinaria, decimal("4444"));
        assert_eq!(calculo.valor_hora_extra, decimal("6667"));
        assert_eq!(calculo.total, decimal("6667"));
        assert_eq!(calculo.recargo, decimal("0.5"));
    }

    #[test]
    fn diez_horas_dan_66667_y_no_66670() {
        let calculo = calcular("800000", "42", "10", "2026-06-15", None).expect("calcula");
        assert_eq!(calculo.total, decimal("66667"));
    }

    #[test]
    fn el_total_coincide_con_el_factor_publicado_por_la_direccion_del_trabajo() {
        for (sueldo, horas) in [("800000", "10"), ("553553", "3.5"), ("2500000", "8")] {
            let calculo = calcular(sueldo, "42", horas, "2026-06-15", None).expect("calcula");
            let esperado = decimal(sueldo) * decimal("0.0083333") * decimal(horas);
            assert!(
                (calculo.total - esperado).abs() <= Decimal::ONE,
                "{sueldo} x {horas}: {} contra {esperado}",
                calculo.total
            );
        }
    }

    #[test]
    fn las_horas_se_aceptan_como_fraccion() {
        let calculo = calcular("800000", "42", "1.5", "2026-06-15", None).expect("calcula");
        assert_eq!(calculo.total, decimal("10000"));
    }

    #[test]
    fn un_recargo_mayor_al_minimo_se_aplica() {
        let calculo = calcular("800000", "42", "1", "2026-06-15", Some("0.75")).expect("calcula");
        assert_eq!(calculo.valor_hora_extra, decimal("7778"));
        let explicito = calcular("800000", "42", "10", "2026-06-15", Some("0.5")).expect("calcula");
        assert_eq!(explicito.total, decimal("66667"));
    }

    #[test]
    fn un_recargo_menor_al_minimo_es_un_error() {
        let error = calcular("800000", "42", "1", "2026-06-15", Some("0.4")).expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
        let negativo =
            calcular("800000", "42", "1", "2026-06-15", Some("-0.5")).expect_err("falla");
        assert_eq!(negativo.codigo(), "PARAMETRO_INVALIDO");
    }

    #[test]
    fn una_jornada_mayor_a_la_maxima_de_la_fecha_es_un_error() {
        let error = calcular("800000", "44", "1", "2026-06-15", None).expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
        assert!(error.to_string().contains("42"));
    }

    #[test]
    fn una_jornada_menor_a_la_maxima_no_tiene_respaldo_oficial() {
        for jornada in ["40", "30", "0"] {
            let error = calcular("800000", jornada, "1", "2026-06-15", None).expect_err("falla");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{jornada}");
        }
    }

    #[test]
    fn la_jornada_maxima_depende_de_la_fecha() {
        let antes = calcular("800000", "44", "1", "2026-04-25", None).expect("calcula");
        assert_eq!(antes.valor_hora_ordinaria, decimal("4242"));
        let despues = calcular("800000", "44", "1", "2026-04-26", None).expect_err("falla");
        assert_eq!(despues.codigo(), "PARAMETRO_INVALIDO");
        let futura = calcular("800000", "40", "1", "2028-05-01", None).expect("calcula");
        assert_eq!(futura.valor_hora_ordinaria, decimal("4667"));
    }

    #[test]
    fn sin_parametros_para_la_fecha_no_calcula() {
        let error = calcular("800000", "45", "1", "2024-04-25", None).expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_NO_VIGENTE");
    }

    #[test]
    fn sueldo_u_horas_invalidos_son_errores() {
        for (sueldo, horas) in [
            ("0", "1"),
            ("-800000", "1"),
            ("800000.5", "1"),
            ("800000", "0"),
            ("800000", "-2"),
        ] {
            let error = calcular(sueldo, "42", horas, "2026-06-15", None).expect_err("falla");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{sueldo} {horas}");
        }
    }

    #[test]
    fn un_valor_enorme_falla_sin_desbordar() {
        let error = calcular_hora_extra(
            Decimal::MAX,
            decimal("42"),
            decimal("1"),
            fecha("2026-06-15"),
            None,
            Utc::now(),
        )
        .expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }

    #[test]
    fn el_desglose_trae_pasos_parametros_y_supuestos() {
        let calculo = calcular("800000", "42", "10", "2026-06-15", None).expect("calcula");
        assert_eq!(calculo.desglose.pasos.len(), 6);
        assert_eq!(calculo.desglose.pasos[2].valor, decimal("4444.44"));
        assert_eq!(calculo.desglose.pasos[5].valor, decimal("66667"));
        let nombres: Vec<&str> = calculo
            .desglose
            .parametros_usados
            .iter()
            .map(|usado| usado.nombre.as_str())
            .collect();
        assert_eq!(
            nombres,
            [
                "jornada.horas_semanales",
                "jornada.recargo_hora_extra_minimo"
            ]
        );
        assert!(calculo.desglose.supuestos.len() >= 3);
        assert!(calculo.fuente.starts_with("https://"));
    }
}
