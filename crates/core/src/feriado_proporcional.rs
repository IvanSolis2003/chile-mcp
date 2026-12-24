use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::{ErrorCalculo, a_pesos, demasiado_grande, paso, paso_en};
use crate::desglose::{Desglose, ParametroUsado, Paso};
use crate::feriados::{self, Calendario, ErrorFeriado};
use crate::normativa::{Tema, parametro_vigente};

const MAXIMO_MESES: i64 = 11;
const MAXIMO_DIAS: i64 = 29;
const MINIMO_FERIADO_ANUAL: Decimal = Decimal::from_parts(15, 0, 0, false, 0);
const MAXIMO_FERIADO_ANUAL: Decimal = Decimal::from_parts(60, 0, 0, false, 0);
const MAXIMO_FERIADO_PENDIENTE: Decimal = Decimal::from_parts(120, 0, 0, false, 0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosFeriado {
    pub meses: i64,
    pub dias: i64,
    pub dias_feriado_anual: Option<Decimal>,
    pub feriado_pendiente: Decimal,
    pub remuneracion_diaria: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ResultadoFeriado {
    pub dias_habiles: Decimal,
    pub dias_inhabiles: u32,
    pub dias_a_indemnizar: Decimal,
    pub remuneracion_diaria: Decimal,
    pub monto: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoFeriadoProporcional {
    pub fecha_termino: NaiveDate,
    #[serde(flatten)]
    pub resultado: ResultadoFeriado,
    pub experimental: bool,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

pub(crate) struct Proyeccion {
    pub resultado: ResultadoFeriado,
    pub pasos: Vec<Paso>,
    pub parametros: Vec<ParametroUsado>,
    pub supuestos: Vec<String>,
    pub fuente: String,
}

fn invalido(mensaje: impl Into<String>) -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido(mensaje.into())
}

fn validar(datos: &DatosFeriado) -> Result<(), ErrorCalculo> {
    if !(0..=MAXIMO_MESES).contains(&datos.meses) {
        return Err(invalido(
            "meses debe estar entre 0 y 11; si el trabajador completó un año o más, el feriado de ese período va en feriado_pendiente",
        ));
    }
    if !(0..=MAXIMO_DIAS).contains(&datos.dias) {
        return Err(invalido("dias debe estar entre 0 y 29"));
    }
    if datos.remuneracion_diaria <= Decimal::ZERO {
        return Err(invalido("la remuneración diaria debe ser mayor que cero"));
    }
    if datos.feriado_pendiente < Decimal::ZERO || datos.feriado_pendiente > MAXIMO_FERIADO_PENDIENTE
    {
        return Err(invalido(
            "feriado_pendiente debe estar entre 0 y 120 días hábiles",
        ));
    }
    if let Some(anual) = datos.dias_feriado_anual
        && (anual < MINIMO_FERIADO_ANUAL
            || anual > MAXIMO_FERIADO_ANUAL
            || !anual.fract().is_zero())
    {
        return Err(invalido(
            "dias_feriado_anual debe ser un número entero de días hábiles entre 15 y 60",
        ));
    }
    if datos.meses == 0 && datos.dias == 0 && datos.feriado_pendiente.is_zero() {
        return Err(invalido(
            "no hay tiempo trabajado ni feriado pendiente que calcular",
        ));
    }

    Ok(())
}

pub(crate) fn proyectar(
    datos: &DatosFeriado,
    fecha_termino: NaiveDate,
    es_habil: &dyn Fn(NaiveDate) -> Result<bool, ErrorFeriado>,
) -> Result<Proyeccion, ErrorCalculo> {
    validar(datos)?;

    let dias_anual_normativa =
        parametro_vigente(Tema::Feriado, "dias_feriado_anual", fecha_termino)?;
    let meses_por_anio = parametro_vigente(Tema::Feriado, "meses_por_anio", fecha_termino)?;
    let dias_por_mes = parametro_vigente(Tema::Feriado, "dias_por_mes", fecha_termino)?;
    let dias_anual = datos
        .dias_feriado_anual
        .unwrap_or(dias_anual_normativa.valor);

    let factor_mensual = dias_anual
        .checked_div(meses_por_anio.valor)
        .ok_or_else(demasiado_grande)?;
    let factor_diario = factor_mensual
        .checked_div(dias_por_mes.valor)
        .ok_or_else(demasiado_grande)?;
    let por_meses = factor_mensual
        .checked_mul(Decimal::from(datos.meses))
        .ok_or_else(demasiado_grande)?;
    let por_dias = factor_diario
        .checked_mul(Decimal::from(datos.dias))
        .ok_or_else(demasiado_grande)?;
    let dias_habiles = datos
        .feriado_pendiente
        .checked_add(por_meses)
        .and_then(|suma| suma.checked_add(por_dias))
        .ok_or_else(demasiado_grande)?;

    let enteros = dias_habiles.trunc().to_u32().ok_or_else(demasiado_grande)?;
    let hay_fraccion = !dias_habiles.fract().is_zero();
    let por_cubrir = enteros + u32::from(hay_fraccion);

    let mut actual = fecha_termino;
    let mut habiles = 0u32;
    let mut inhabiles = 0u32;
    while habiles < por_cubrir {
        actual = actual
            .succ_opt()
            .ok_or_else(|| invalido("la fecha de término está fuera de rango"))?;
        if es_habil(actual)? {
            habiles += 1;
        } else {
            inhabiles += 1;
        }
    }

    let dias_a_indemnizar = dias_habiles
        .checked_add(Decimal::from(inhabiles))
        .ok_or_else(demasiado_grande)?;
    let monto = a_pesos(
        dias_a_indemnizar
            .checked_mul(datos.remuneracion_diaria)
            .ok_or_else(demasiado_grande)?,
    );

    let mut pasos = vec![
        paso_en(
            "Días hábiles por mes",
            "días de feriado anual ÷ 12",
            factor_mensual.round_dp(4),
            "dias_habiles",
        ),
        paso_en(
            "Días hábiles por día trabajado",
            "factor mensual ÷ 30",
            factor_diario.round_dp(6),
            "dias_habiles",
        ),
        paso_en(
            "Días hábiles por los meses",
            "factor mensual × meses",
            por_meses.round_dp(4),
            "dias_habiles",
        ),
        paso_en(
            "Días hábiles por los días sueltos",
            "factor por día × días",
            por_dias.round_dp(4),
            "dias_habiles",
        ),
    ];
    if !datos.feriado_pendiente.is_zero() {
        pasos.push(paso_en(
            "Feriado pendiente",
            "días hábiles ya devengados y no tomados",
            datos.feriado_pendiente,
            "dias_habiles",
        ));
    }
    pasos.extend([
        paso_en(
            "Días hábiles a indemnizar",
            "feriado pendiente + por los meses + por los días sueltos",
            dias_habiles.round_dp(2),
            "dias_habiles",
        ),
        paso_en(
            "Días inhábiles comprendidos",
            "sábados, domingos y festivos entre el día siguiente al término y el último día hábil usado",
            Decimal::from(inhabiles),
            "dias",
        ),
        paso_en(
            "Días a indemnizar",
            "días hábiles + días inhábiles",
            dias_a_indemnizar.round_dp(2),
            "dias",
        ),
        paso(
            "Monto",
            "días a indemnizar × remuneración diaria, al peso más cercano",
            monto,
        ),
    ]);

    let mut parametros = vec![
        ParametroUsado::de(Tema::Feriado, meses_por_anio),
        ParametroUsado::de(Tema::Feriado, dias_por_mes),
    ];
    if datos.dias_feriado_anual.is_none() {
        parametros.insert(0, ParametroUsado::de(Tema::Feriado, dias_anual_normativa));
    }

    Ok(Proyeccion {
        resultado: ResultadoFeriado {
            dias_habiles: dias_habiles.round_dp(2),
            dias_inhabiles: inhabiles,
            dias_a_indemnizar: dias_a_indemnizar.round_dp(2),
            remuneracion_diaria: datos.remuneracion_diaria,
            monto,
        },
        pasos,
        parametros,
        supuestos: vec![
            "El día sábado se considera siempre inhábil para el feriado (artículo 69).".to_string(),
            "Los días hábiles se cuentan desde el día siguiente al término del contrato y se les suman los sábados, domingos y festivos comprendidos.".to_string(),
            "Una fracción de día se cubre en el día hábil siguiente y los días inhábiles que la anteceden se suman (ORD. 826/13 de la Dirección del Trabajo).".to_string(),
            "El monto usa los días exactos, sin redondear a dos decimales; los días del resultado se muestran con dos decimales.".to_string(),
            "La remuneración diaria se recibe ya calculada: sueldo si es fijo, promedio de los últimos tres meses si es variable, o ambos si es mixta.".to_string(),
            "El feriado pendiente se suma a los días proporcionales antes de contar el calendario; supuesto propio, no está tratado en las páginas de la Dirección del Trabajo consultadas.".to_string(),
        ],
        fuente: dias_anual_normativa.fuente_url.clone(),
    })
}

pub fn calcular_feriado_proporcional(
    datos: &DatosFeriado,
    fecha_termino: NaiveDate,
    ahora: DateTime<Utc>,
) -> Result<CalculoFeriadoProporcional, ErrorCalculo> {
    let proyeccion = proyectar(datos, fecha_termino, &|fecha| {
        Ok(feriados::es_dia_habil(fecha, Calendario::LunesAViernes, ahora)?.es_habil)
    })?;

    Ok(CalculoFeriadoProporcional {
        fecha_termino,
        resultado: proyeccion.resultado,
        experimental: true,
        desglose: Desglose {
            pasos: proyeccion.pasos,
            parametros_usados: proyeccion.parametros,
            supuestos: proyeccion.supuestos,
        },
        fuente: proyeccion.fuente,
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use chrono::Datelike;
    use chrono::{TimeZone, Weekday};

    use super::*;

    fn ahora() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 24, 15, 0, 0).unwrap()
    }

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    fn decimal(texto: &str) -> Decimal {
        texto.parse().unwrap()
    }

    fn datos(meses: i64, dias: i64, pendiente: &str) -> DatosFeriado {
        DatosFeriado {
            meses,
            dias,
            dias_feriado_anual: None,
            feriado_pendiente: decimal(pendiente),
            remuneracion_diaria: Decimal::from(30_000),
        }
    }

    fn calendario_2021(dia: NaiveDate) -> Result<bool, ErrorFeriado> {
        Ok(!matches!(dia.weekday(), Weekday::Sat | Weekday::Sun))
    }

    fn mensaje(resultado: Result<CalculoFeriadoProporcional, ErrorCalculo>) -> String {
        resultado.unwrap_err().to_string()
    }

    #[test]
    fn el_ejemplo_de_la_direccion_del_trabajo_da_14_08_dias() {
        let proyeccion =
            proyectar(&datos(8, 2, "0"), fecha("2021-11-17"), &calendario_2021).unwrap();
        assert_eq!(proyeccion.resultado.dias_habiles, decimal("10.08"));
        assert_eq!(proyeccion.resultado.dias_inhabiles, 4);
        assert_eq!(proyeccion.resultado.dias_a_indemnizar, decimal("14.08"));
        assert_eq!(proyeccion.resultado.monto, Decimal::from(422_500));
    }

    #[test]
    fn la_fraccion_pasa_al_dia_habil_siguiente_y_suma_el_fin_de_semana() {
        let proyeccion =
            proyectar(&datos(3, 0, "0"), fecha("2021-11-16"), &calendario_2021).unwrap();
        assert_eq!(proyeccion.resultado.dias_habiles, decimal("3.75"));
        assert_eq!(proyeccion.resultado.dias_inhabiles, 2);
        assert_eq!(proyeccion.resultado.dias_a_indemnizar, decimal("5.75"));
    }

    #[test]
    fn los_dias_inhabiles_tras_el_ultimo_dia_habil_no_se_cuentan() {
        let proyeccion =
            proyectar(&datos(0, 0, "2"), fecha("2021-11-18"), &calendario_2021).unwrap();
        assert_eq!(proyeccion.resultado.dias_inhabiles, 2);
        assert_eq!(proyeccion.resultado.dias_a_indemnizar, decimal("4"));
        let sin_fin_de_semana =
            proyectar(&datos(0, 0, "1"), fecha("2021-11-16"), &calendario_2021).unwrap();
        assert_eq!(sin_fin_de_semana.resultado.dias_inhabiles, 0);
    }

    #[test]
    fn un_festivo_cuenta_como_dia_inhabil_con_el_calendario_real() {
        let calculo =
            calcular_feriado_proporcional(&datos(0, 0, "3"), fecha("2026-12-23"), ahora()).unwrap();
        assert_eq!(calculo.resultado.dias_inhabiles, 3);
        assert_eq!(calculo.resultado.dias_a_indemnizar, decimal("6"));
        assert_eq!(calculo.resultado.monto, Decimal::from(180_000));
        assert!(calculo.experimental);
        assert!(!calculo.desglose.pasos.is_empty());
        assert!(!calculo.desglose.parametros_usados.is_empty());
    }

    #[test]
    fn los_dias_de_feriado_anual_cambian_el_factor() {
        let mut con_progresivo = datos(6, 0, "0");
        con_progresivo.dias_feriado_anual = Some(Decimal::from(18));
        let proyeccion = proyectar(&con_progresivo, fecha("2021-11-16"), &calendario_2021).unwrap();
        assert_eq!(proyeccion.resultado.dias_habiles, decimal("9"));
    }

    #[test]
    fn sin_feriados_del_anio_responde_fecha_fuera_de_rango() {
        let error = calcular_feriado_proporcional(&datos(1, 0, "0"), fecha("2030-05-15"), ahora())
            .unwrap_err();
        assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
    }

    #[test]
    fn rechaza_datos_no_validos() {
        let termino = fecha("2026-12-23");
        let con = |cambio: &dyn Fn(&mut DatosFeriado)| {
            let mut base = datos(2, 3, "0");
            cambio(&mut base);
            calcular_feriado_proporcional(&base, termino, ahora())
        };
        assert!(mensaje(con(&|d| d.meses = 12)).contains("meses"));
        assert!(mensaje(con(&|d| d.meses = -1)).contains("meses"));
        assert!(mensaje(con(&|d| d.dias = 30)).contains("dias"));
        assert!(mensaje(con(&|d| d.remuneracion_diaria = Decimal::ZERO)).contains("remuneración"));
        assert!(mensaje(con(&|d| d.feriado_pendiente = Decimal::from(-1))).contains("pendiente"));
        assert!(mensaje(con(&|d| d.feriado_pendiente = Decimal::from(121))).contains("pendiente"));
        assert!(
            mensaje(con(&|d| d.dias_feriado_anual = Some(Decimal::from(14))))
                .contains("dias_feriado_anual")
        );
        assert!(
            mensaje(con(&|d| d.dias_feriado_anual = Some(decimal("15.5"))))
                .contains("dias_feriado_anual")
        );
        assert!(
            mensaje(con(&|d| {
                d.meses = 0;
                d.dias = 0;
            }))
            .contains("no hay tiempo")
        );
        assert_eq!(
            con(&|d| d.meses = 12).unwrap_err().codigo(),
            "PARAMETRO_INVALIDO"
        );
    }
}
