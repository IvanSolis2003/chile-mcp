use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::{ErrorCalculo, a_pesos, demasiado_grande, paso, paso_en};
use crate::desglose::{Desglose, ParametroUsado};
use crate::feriado_proporcional::{DatosFeriado, ResultadoFeriado, proyectar};
use crate::feriados::{self, Calendario};
use crate::normativa::{ErrorNormativa, Parametro, Tema, parametro_vigente};

const CAUSAL_ADMITIDA: &str = "necesidades_de_la_empresa";
const CONTRATO_ADMITIDO: &str = "indefinido";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaFiniquito {
    pub fecha_inicio: NaiveDate,
    pub fecha_termino: NaiveDate,
    pub fecha_pago: NaiveDate,
    pub base_indemnizatoria: Decimal,
    pub aviso_30_dias: bool,
    pub causal: String,
    pub tipo_contrato: String,
    pub trabajadora_casa_particular: bool,
    pub indemnizacion_pactada: bool,
    pub feriado: Option<DatosFeriado>,
    pub remuneraciones_pendientes: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UfUsada {
    pub valor: Decimal,
    pub fecha: NaiveDate,
    pub fuente: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoFiniquito {
    pub experimental: bool,
    pub anios_completos: u32,
    pub fraccion_superior_a_seis_meses: bool,
    pub dias_indemnizacion: Decimal,
    pub tope_de_dias_aplicado: bool,
    pub base_indemnizatoria: Decimal,
    pub base_usada: Decimal,
    pub tope_base: Decimal,
    pub tope_base_aplicado: bool,
    pub uf: UfUsada,
    pub indemnizacion_anios_servicio: Decimal,
    pub indemnizacion_aviso_previo: Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feriado: Option<ResultadoFeriado>,
    pub remuneraciones_pendientes: Decimal,
    pub total: Decimal,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn invalido(mensaje: impl Into<String>) -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido(mensaje.into())
}

fn texto_normalizado(texto: &str) -> String {
    texto.trim().to_lowercase()
}

fn maximo_de_dias(fecha_inicio: NaiveDate) -> Result<&'static Parametro, ErrorCalculo> {
    match parametro_vigente(
        Tema::Indemnizaciones,
        "maximo_dias_indemnizacion",
        fecha_inicio,
    ) {
        Err(ErrorNormativa::NoVigente {
            desde: Some(desde), ..
        }) => Err(invalido(format!(
            "los contratos anteriores al {} no están soportados: no tienen el tope general de la indemnización y no se calculan aquí",
            desde.format("%d-%m-%Y")
        ))),
        otro => Ok(otro?),
    }
}

pub fn fecha_de_uf(fecha_pago: NaiveDate) -> Result<NaiveDate, ErrorCalculo> {
    fecha_pago
        .with_day(1)
        .and_then(|primero| primero.pred_opt())
        .ok_or_else(|| invalido("la fecha de pago está fuera de rango"))
}

pub fn validar(entrada: &EntradaFiniquito) -> Result<(), ErrorCalculo> {
    let causal = texto_normalizado(&entrada.causal);
    if causal != CAUSAL_ADMITIDA {
        return Err(invalido(format!(
            "solo se calcula el término por necesidades de la empresa (artículo 161); la causal '{}' no está soportada",
            entrada.causal.trim()
        )));
    }
    match texto_normalizado(&entrada.tipo_contrato).as_str() {
        CONTRATO_ADMITIDO => {}
        "obra_o_faena" | "por_obra_o_faena" | "obra" | "faena" => {
            return Err(invalido(
                "los contratos por obra o faena no están soportados",
            ));
        }
        _ => {
            return Err(invalido(
                "solo se calcula con contrato indefinido (tipo_contrato = indefinido)",
            ));
        }
    }
    if entrada.trabajadora_casa_particular {
        return Err(invalido(
            "las trabajadoras de casa particular tienen reglas propias y no están soportadas",
        ));
    }
    if entrada.indemnizacion_pactada {
        return Err(invalido(
            "las indemnizaciones o topes pactados en el contrato no están soportados",
        ));
    }
    if entrada.fecha_termino < entrada.fecha_inicio {
        return Err(invalido(
            "la fecha de término no puede ser anterior a la de inicio",
        ));
    }
    if entrada.fecha_pago < entrada.fecha_termino {
        return Err(invalido(
            "la fecha de pago no puede ser anterior a la de término",
        ));
    }
    maximo_de_dias(entrada.fecha_inicio)?;
    if entrada.base_indemnizatoria <= Decimal::ZERO
        || !entrada.base_indemnizatoria.fract().is_zero()
    {
        return Err(invalido(
            "la base indemnizatoria debe venir en pesos enteros y ser mayor que cero",
        ));
    }
    if entrada.remuneraciones_pendientes < Decimal::ZERO
        || !entrada.remuneraciones_pendientes.fract().is_zero()
    {
        return Err(invalido(
            "las remuneraciones pendientes deben venir en pesos enteros, sin decimales",
        ));
    }

    Ok(())
}

fn anios_de_servicio(
    inicio: NaiveDate,
    termino: NaiveDate,
    fraccion_minima_meses: u32,
) -> Result<(u32, bool), ErrorCalculo> {
    let fuera_de_rango = || invalido("las fechas del contrato están fuera de rango");
    let mut completos =
        u32::try_from((termino.year() - inicio.year()).max(0)).map_err(|_| fuera_de_rango())?;
    let hito = loop {
        let hito = inicio
            .checked_add_months(Months::new(12 * completos))
            .ok_or_else(fuera_de_rango)?;
        if hito <= termino {
            break hito;
        }
        completos -= 1;
    };
    let limite_de_la_fraccion = hito
        .checked_add_months(Months::new(fraccion_minima_meses))
        .ok_or_else(fuera_de_rango)?;

    Ok((completos, limite_de_la_fraccion < termino))
}

pub fn calcular_finiquito(
    entrada: &EntradaFiniquito,
    uf: &UfUsada,
    ahora: DateTime<Utc>,
) -> Result<CalculoFiniquito, ErrorCalculo> {
    validar(entrada)?;
    if uf.valor <= Decimal::ZERO {
        return Err(invalido("el valor de la UF debe ser mayor que cero"));
    }

    let dias_por_anio = parametro_vigente(
        Tema::Indemnizaciones,
        "dias_por_anio_de_servicio",
        entrada.fecha_termino,
    )?;
    let fraccion_minima = parametro_vigente(
        Tema::Indemnizaciones,
        "fraccion_minima_meses",
        entrada.fecha_termino,
    )?;
    let maximo_dias = maximo_de_dias(entrada.fecha_inicio)?;
    let aviso_dias = parametro_vigente(
        Tema::Indemnizaciones,
        "aviso_previo_dias",
        entrada.fecha_termino,
    )?;
    let dias_por_mes =
        parametro_vigente(Tema::Indemnizaciones, "dias_por_mes", entrada.fecha_termino)?;
    let tope_uf = parametro_vigente(Tema::Indemnizaciones, "tope_base_uf", entrada.fecha_pago)?;

    let (completos, fraccion) = anios_de_servicio(
        entrada.fecha_inicio,
        entrada.fecha_termino,
        fraccion_minima
            .valor
            .to_u32()
            .ok_or_else(demasiado_grande)?,
    )?;
    let anios_computables = if completos >= 1 {
        completos + u32::from(fraccion)
    } else {
        0
    };
    let dias_sin_tope = Decimal::from(anios_computables)
        .checked_mul(dias_por_anio.valor)
        .ok_or_else(demasiado_grande)?;
    let tope_de_dias_aplicado = dias_sin_tope > maximo_dias.valor;
    let dias_indemnizacion = dias_sin_tope.min(maximo_dias.valor);

    let tope_base = tope_uf
        .valor
        .checked_mul(uf.valor)
        .ok_or_else(demasiado_grande)?;
    let tope_base_aplicado = entrada.base_indemnizatoria > tope_base;
    let base_usada = entrada.base_indemnizatoria.min(tope_base);

    let indemnizacion_anios = a_pesos(
        base_usada
            .checked_mul(dias_indemnizacion)
            .and_then(|monto| monto.checked_div(dias_por_mes.valor))
            .ok_or_else(demasiado_grande)?,
    );
    let indemnizacion_aviso = if entrada.aviso_30_dias {
        Decimal::ZERO
    } else {
        a_pesos(
            base_usada
                .checked_mul(aviso_dias.valor)
                .and_then(|monto| monto.checked_div(dias_por_mes.valor))
                .ok_or_else(demasiado_grande)?,
        )
    };

    let feriado = entrada
        .feriado
        .as_ref()
        .map(|datos| {
            proyectar(datos, entrada.fecha_termino, &|fecha| {
                Ok(feriados::es_dia_habil(fecha, Calendario::LunesAViernes, ahora)?.es_habil)
            })
        })
        .transpose()?;
    let monto_feriado = feriado
        .as_ref()
        .map_or(Decimal::ZERO, |proyeccion| proyeccion.resultado.monto);

    let total = indemnizacion_anios
        .checked_add(indemnizacion_aviso)
        .and_then(|suma| suma.checked_add(monto_feriado))
        .and_then(|suma| suma.checked_add(entrada.remuneraciones_pendientes))
        .ok_or_else(demasiado_grande)?;

    let mut pasos = vec![
        paso_en(
            "Años completos de servicio",
            "años cumplidos entre el inicio y el término, de fecha a igual fecha",
            Decimal::from(completos),
            "anios",
        ),
        paso_en(
            "Fracción superior a seis meses",
            "sí si, después de los años completos, pasaron más de seis meses",
            Decimal::from(u32::from(fraccion)),
            "1 = sí, 0 = no",
        ),
        paso_en(
            "Días de remuneración por años de servicio",
            "años computables × 30, con máximo de 330; 0 si el contrato duró menos de un año",
            dias_indemnizacion,
            "dias",
        ),
        paso(
            "Tope de la base",
            "90 UF × valor de la UF del último día del mes anterior al pago",
            tope_base.round_dp(2),
        ),
        paso(
            "Base usada",
            "el menor entre la base informada y el tope",
            base_usada,
        ),
        paso(
            "Indemnización por años de servicio",
            "base usada × días de remuneración ÷ 30, al peso más cercano",
            indemnizacion_anios,
        ),
        paso(
            "Indemnización sustitutiva del aviso previo",
            "base usada × 30 ÷ 30 si no hubo aviso con 30 días; 0 si lo hubo",
            indemnizacion_aviso,
        ),
    ];
    let mut parametros = vec![
        ParametroUsado::de(Tema::Indemnizaciones, dias_por_anio),
        ParametroUsado::de(Tema::Indemnizaciones, fraccion_minima),
        ParametroUsado::de(Tema::Indemnizaciones, maximo_dias),
        ParametroUsado::de(Tema::Indemnizaciones, aviso_dias),
        ParametroUsado::de(Tema::Indemnizaciones, dias_por_mes),
        ParametroUsado::de(Tema::Indemnizaciones, tope_uf),
    ];
    let mut supuestos = vec![
        "Solo término por necesidades de la empresa (artículo 161), con contrato indefinido iniciado desde el 14-08-1981.".to_string(),
        "El año de servicio se cuenta de fecha a igual fecha; la fracción cuenta solo si es superior a seis meses y, si el día no existe en el mes de llegada, se usa el último día de ese mes.".to_string(),
        "El contrato debe haber completado a lo menos un año para tener derecho a la indemnización por años de servicio.".to_string(),
        "La base indemnizatoria se recibe ya calculada: última remuneración mensual devengada, sin sobretiempo ni beneficios que se pagan una vez al año.".to_string(),
        "Cada componente se redondea al peso más cercano y el total es la suma de los componentes redondeados.".to_string(),
        "No descuenta el aporte del empleador al seguro de cesantía, cotizaciones, préstamos ni anticipos.".to_string(),
    ];
    let resultado_feriado = feriado.map(|proyeccion| {
        pasos.extend(proyeccion.pasos.into_iter().map(|mut paso| {
            paso.concepto = format!("Feriado: {}", paso.concepto);
            paso
        }));
        parametros.extend(proyeccion.parametros);
        supuestos.extend(proyeccion.supuestos);
        proyeccion.resultado
    });
    pasos.push(paso(
        "Remuneraciones pendientes",
        "monto informado",
        entrada.remuneraciones_pendientes,
    ));
    pasos.push(paso(
        "Total",
        "indemnización por años + aviso previo + feriado + remuneraciones pendientes",
        total,
    ));

    Ok(CalculoFiniquito {
        experimental: true,
        anios_completos: completos,
        fraccion_superior_a_seis_meses: fraccion,
        dias_indemnizacion,
        tope_de_dias_aplicado,
        base_indemnizatoria: entrada.base_indemnizatoria,
        base_usada,
        tope_base: tope_base.round_dp(2),
        tope_base_aplicado,
        uf: uf.clone(),
        indemnizacion_anios_servicio: indemnizacion_anios,
        indemnizacion_aviso_previo: indemnizacion_aviso,
        feriado: resultado_feriado,
        remuneraciones_pendientes: entrada.remuneraciones_pendientes,
        total,
        desglose: Desglose {
            pasos,
            parametros_usados: parametros,
            supuestos,
        },
        fuente: tope_uf.fuente_url.clone(),
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use chrono::TimeZone;

    use super::*;

    fn ahora() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 24, 15, 0, 0).unwrap()
    }

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    fn uf() -> UfUsada {
        UfUsada {
            valor: Decimal::from(39_000),
            fecha: fecha("2026-11-30"),
            fuente: "fija".to_string(),
        }
    }

    fn entrada(inicio: &str, termino: &str) -> EntradaFiniquito {
        EntradaFiniquito {
            fecha_inicio: fecha(inicio),
            fecha_termino: fecha(termino),
            fecha_pago: fecha(termino),
            base_indemnizatoria: Decimal::from(1_000_000),
            aviso_30_dias: true,
            causal: "necesidades_de_la_empresa".to_string(),
            tipo_contrato: "indefinido".to_string(),
            trabajadora_casa_particular: false,
            indemnizacion_pactada: false,
            feriado: None,
            remuneraciones_pendientes: Decimal::ZERO,
        }
    }

    fn calcular(entrada: &EntradaFiniquito) -> CalculoFiniquito {
        calcular_finiquito(entrada, &uf(), ahora()).unwrap()
    }

    fn error(entrada: &EntradaFiniquito) -> String {
        let error = calcular_finiquito(entrada, &uf(), ahora()).unwrap_err();
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{error}");
        error.to_string()
    }

    #[test]
    fn exactamente_un_anio_da_una_remuneracion() {
        let calculo = calcular(&entrada("2025-03-01", "2026-03-01"));
        assert_eq!(calculo.anios_completos, 1);
        assert!(!calculo.fraccion_superior_a_seis_meses);
        assert_eq!(calculo.dias_indemnizacion, Decimal::from(30));
        assert_eq!(
            calculo.indemnizacion_anios_servicio,
            Decimal::from(1_000_000)
        );
        assert_eq!(calculo.total, Decimal::from(1_000_000));
    }

    #[test]
    fn un_dia_antes_del_aniversario_no_completa_el_anio() {
        let calculo = calcular(&entrada("2025-03-01", "2026-02-28"));
        assert_eq!(calculo.anios_completos, 0);
        assert_eq!(calculo.indemnizacion_anios_servicio, Decimal::ZERO);
        assert_eq!(calculo.dias_indemnizacion, Decimal::ZERO);
    }

    #[test]
    fn seis_meses_exactos_no_suman_un_anio_y_seis_meses_y_un_dia_si() {
        let exactos = calcular(&entrada("2025-03-01", "2026-09-01"));
        assert_eq!(exactos.anios_completos, 1);
        assert!(!exactos.fraccion_superior_a_seis_meses);
        assert_eq!(
            exactos.indemnizacion_anios_servicio,
            Decimal::from(1_000_000)
        );
        let un_dia_mas = calcular(&entrada("2025-03-01", "2026-09-02"));
        assert!(un_dia_mas.fraccion_superior_a_seis_meses);
        assert_eq!(
            un_dia_mas.indemnizacion_anios_servicio,
            Decimal::from(2_000_000)
        );
    }

    #[test]
    fn la_fraccion_se_cuenta_con_el_ultimo_dia_del_mes_si_el_dia_no_existe() {
        let sin_fraccion = calcular(&entrada("2025-08-31", "2027-02-28"));
        assert!(!sin_fraccion.fraccion_superior_a_seis_meses);
        let con_fraccion = calcular(&entrada("2025-08-31", "2027-03-01"));
        assert!(con_fraccion.fraccion_superior_a_seis_meses);
    }

    #[test]
    fn once_anios_llegan_al_tope_de_330_dias_y_doce_no_lo_superan() {
        let once = calcular(&entrada("2015-01-01", "2026-01-01"));
        assert_eq!(once.dias_indemnizacion, Decimal::from(330));
        assert!(!once.tope_de_dias_aplicado);
        assert_eq!(once.indemnizacion_anios_servicio, Decimal::from(11_000_000));
        let doce = calcular(&entrada("2014-01-01", "2026-01-01"));
        assert_eq!(doce.anios_completos, 12);
        assert_eq!(doce.dias_indemnizacion, Decimal::from(330));
        assert!(doce.tope_de_dias_aplicado);
        assert_eq!(doce.indemnizacion_anios_servicio, Decimal::from(11_000_000));
        let diez_y_siete_meses = calcular(&entrada("2015-06-01", "2026-01-02"));
        assert_eq!(diez_y_siete_meses.anios_completos, 10);
        assert!(diez_y_siete_meses.fraccion_superior_a_seis_meses);
        assert_eq!(diez_y_siete_meses.dias_indemnizacion, Decimal::from(330));
    }

    #[test]
    fn la_base_se_limita_a_90_uf_del_mes_anterior_al_pago() {
        let mut sobre = entrada("2024-03-01", "2026-03-01");
        sobre.base_indemnizatoria = Decimal::from(5_000_000);
        let calculo = calcular(&sobre);
        assert_eq!(calculo.tope_base, Decimal::from(3_510_000));
        assert!(calculo.tope_base_aplicado);
        assert_eq!(calculo.base_usada, Decimal::from(3_510_000));
        assert_eq!(
            calculo.indemnizacion_anios_servicio,
            Decimal::from(7_020_000)
        );
        let mut bajo = entrada("2024-03-01", "2026-03-01");
        bajo.base_indemnizatoria = Decimal::from(2_000_000);
        let calculo = calcular(&bajo);
        assert!(!calculo.tope_base_aplicado);
        assert_eq!(calculo.base_usada, Decimal::from(2_000_000));
        let mut justo = entrada("2024-03-01", "2026-03-01");
        justo.base_indemnizatoria = Decimal::from(3_510_000);
        assert!(!calcular(&justo).tope_base_aplicado);
    }

    #[test]
    fn el_aviso_previo_se_paga_solo_si_no_hubo_aviso_y_tambien_con_tope() {
        let mut sin_aviso = entrada("2025-03-01", "2026-03-01");
        sin_aviso.aviso_30_dias = false;
        sin_aviso.base_indemnizatoria = Decimal::from(5_000_000);
        let calculo = calcular(&sin_aviso);
        assert_eq!(calculo.indemnizacion_aviso_previo, Decimal::from(3_510_000));
        assert_eq!(
            calculo.total,
            calculo.indemnizacion_anios_servicio + calculo.indemnizacion_aviso_previo
        );
        let con_aviso = calcular(&entrada("2025-03-01", "2026-03-01"));
        assert_eq!(con_aviso.indemnizacion_aviso_previo, Decimal::ZERO);
    }

    #[test]
    fn un_contrato_de_menos_de_un_anio_solo_paga_el_aviso_previo() {
        let mut corto = entrada("2026-01-01", "2026-09-01");
        corto.aviso_30_dias = false;
        let calculo = calcular(&corto);
        assert_eq!(calculo.indemnizacion_anios_servicio, Decimal::ZERO);
        assert_eq!(calculo.indemnizacion_aviso_previo, Decimal::from(1_000_000));
    }

    #[test]
    fn suma_el_feriado_y_las_remuneraciones_pendientes_por_separado() {
        let mut completo = entrada("2025-03-01", "2026-12-23");
        completo.fecha_pago = fecha("2026-12-30");
        completo.aviso_30_dias = false;
        completo.remuneraciones_pendientes = Decimal::from(250_000);
        completo.feriado = Some(DatosFeriado {
            meses: 0,
            dias: 0,
            dias_feriado_anual: None,
            feriado_pendiente: Decimal::from(3),
            remuneracion_diaria: Decimal::from(30_000),
        });
        let calculo = calcular(&completo);
        let feriado = calculo.feriado.as_ref().unwrap();
        assert_eq!(feriado.monto, Decimal::from(180_000));
        assert_eq!(
            calculo.indemnizacion_anios_servicio,
            Decimal::from(2_000_000)
        );
        assert_eq!(calculo.indemnizacion_aviso_previo, Decimal::from(1_000_000));
        assert_eq!(calculo.total, Decimal::from(3_430_000));
        assert!(calculo.experimental);
        assert!(
            calculo
                .desglose
                .pasos
                .iter()
                .any(|paso| paso.concepto.starts_with("Feriado: "))
        );
    }

    #[test]
    fn la_uf_es_la_del_ultimo_dia_del_mes_anterior_al_pago() {
        assert_eq!(
            fecha_de_uf(fecha("2026-12-24")).unwrap(),
            fecha("2026-11-30")
        );
        assert_eq!(
            fecha_de_uf(fecha("2026-01-05")).unwrap(),
            fecha("2025-12-31")
        );
        assert_eq!(
            fecha_de_uf(fecha("2026-03-01")).unwrap(),
            fecha("2026-02-28")
        );
    }

    #[test]
    fn rechaza_los_casos_no_soportados_con_un_mensaje_claro() {
        let base = entrada("2025-03-01", "2026-03-01");
        let con = |cambio: &dyn Fn(&mut EntradaFiniquito)| {
            let mut copia = base.clone();
            cambio(&mut copia);
            error(&copia)
        };
        assert!(con(&|e| e.causal = "renuncia".to_string()).contains("renuncia"));
        assert!(con(&|e| e.tipo_contrato = "obra_o_faena".to_string()).contains("obra o faena"));
        assert!(con(&|e| e.tipo_contrato = "plazo_fijo".to_string()).contains("indefinido"));
        assert!(con(&|e| e.trabajadora_casa_particular = true).contains("casa particular"));
        assert!(con(&|e| e.indemnizacion_pactada = true).contains("pactados"));
        assert!(con(&|e| e.fecha_inicio = fecha("1981-08-13")).contains("14-08-1981"));
        assert!(con(&|e| e.fecha_termino = fecha("2025-02-28")).contains("término"));
        assert!(con(&|e| e.fecha_pago = fecha("2026-02-28")).contains("pago"));
        assert!(con(&|e| e.base_indemnizatoria = Decimal::ZERO).contains("base indemnizatoria"));
        assert!(con(&|e| e.remuneraciones_pendientes = Decimal::from(-1)).contains("pendientes"));
        let mut antiguo = base.clone();
        antiguo.fecha_inicio = fecha("1981-08-14");
        assert!(calcular_finiquito(&antiguo, &uf(), ahora()).is_ok());
    }

    #[test]
    fn un_feriado_sin_datos_del_anio_responde_fecha_fuera_de_rango() {
        let mut lejano = entrada("2025-03-01", "2030-03-01");
        lejano.feriado = Some(DatosFeriado {
            meses: 1,
            dias: 0,
            dias_feriado_anual: None,
            feriado_pendiente: Decimal::ZERO,
            remuneracion_diaria: Decimal::from(30_000),
        });
        let error = calcular_finiquito(&lejano, &uf(), ahora()).unwrap_err();
        assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
    }
}
