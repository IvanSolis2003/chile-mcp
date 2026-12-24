use std::str::FromStr;

use chile_core::calculo::ErrorCalculo;
use chile_core::consultas::{
    LIMITES_FERIADOS, LIMITES_GRATIFICACION, LIMITES_HONORARIOS, LIMITES_HORA_EXTRA,
    LIMITES_REAJUSTE, LIMITES_RUT,
};
use chile_core::feriados::{self, Calendario, ErrorFeriado};
use chile_core::gratificacion::{self, Periodo};
use chile_core::rut::{self, ErrorRut};
use chile_core::{entradas, honorarios, hora_extra, reajuste};
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

struct ErrorSalida {
    codigo: &'static str,
    mensaje: String,
}

fn invalido(mensaje: impl Into<String>) -> ErrorSalida {
    ErrorSalida {
        codigo: "PARAMETRO_INVALIDO",
        mensaje: mensaje.into(),
    }
}

impl From<ErrorCalculo> for ErrorSalida {
    fn from(error: ErrorCalculo) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

impl From<ErrorRut> for ErrorSalida {
    fn from(error: ErrorRut) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

impl From<ErrorFeriado> for ErrorSalida {
    fn from(error: ErrorFeriado) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Numero {
    Numero(serde_json::Number),
    Texto(String),
}

impl Numero {
    fn texto(&self) -> String {
        match self {
            Self::Numero(numero) => numero.to_string(),
            Self::Texto(texto) => texto.clone(),
        }
    }
}

#[derive(Deserialize)]
struct EntradaRut {
    rut: String,
}

#[derive(Deserialize)]
struct EntradaDiaHabil {
    fecha: String,
    calendario: Option<String>,
}

#[derive(Deserialize)]
struct EntradaSuma {
    fecha: String,
    dias: i64,
    calendario: Option<String>,
}

#[derive(Deserialize)]
struct EntradaHonorarios {
    monto: Numero,
    tipo_monto: String,
    fecha_emision: String,
}

#[derive(Deserialize)]
struct EntradaHoraExtra {
    sueldo_mensual: Numero,
    jornada_semanal: Numero,
    horas_extra: Numero,
    fecha: String,
    recargo: Option<Numero>,
}

#[derive(Deserialize)]
struct EntradaReajuste {
    monto: Numero,
    mes_inicial: String,
    mes_final: String,
    indice_inicial: Numero,
    indice_final: Numero,
}

#[derive(Deserialize)]
struct EntradaGratificacion {
    remuneracion_mensual: Option<Numero>,
    fecha: Option<String>,
    remuneraciones_anuales: Option<Numero>,
    anio: Option<i32>,
}

fn leer_ahora(texto: &str) -> Result<DateTime<Utc>, ErrorSalida> {
    DateTime::parse_from_rfc3339(texto.trim())
        .map(|ahora| ahora.with_timezone(&Utc))
        .map_err(|_| invalido("la hora de consulta debe venir en formato RFC 3339"))
}

fn calendario(texto: Option<&str>) -> Result<Calendario, ErrorSalida> {
    Ok(texto.map_or(Ok(Calendario::default()), Calendario::from_str)?)
}

fn serializar<T: Serialize>(resultado: Result<T, ErrorSalida>, limitaciones: &str) -> String {
    let valor = resultado
        .and_then(|datos| match serde_json::to_value(datos) {
            Ok(Value::Object(mut campos)) => {
                campos.insert(
                    "limitaciones".to_string(),
                    Value::String(limitaciones.to_string()),
                );
                Ok(Value::Object(campos))
            }
            _ => Err(ErrorSalida {
                codigo: "DATOS_INVALIDOS",
                mensaje: "no se pudo armar la respuesta".to_string(),
            }),
        })
        .unwrap_or_else(|error| json!({"codigo": error.codigo, "mensaje": error.mensaje}));

    serde_json::to_string(&valor).unwrap_or_else(|_| {
        r#"{"codigo":"DATOS_INVALIDOS","mensaje":"no se pudo armar la respuesta"}"#.to_string()
    })
}

fn ejecutar<E: DeserializeOwned, T: Serialize>(
    entrada: &str,
    ahora: &str,
    limitaciones: &str,
    calculo: impl FnOnce(E, DateTime<Utc>) -> Result<T, ErrorSalida>,
) -> String {
    let resultado = leer_ahora(ahora).and_then(|ahora| {
        let entrada: E = serde_json::from_str(entrada)
            .map_err(|_| invalido("la entrada no es un JSON con los campos esperados"))?;
        calculo(entrada, ahora)
    });
    serializar(resultado, limitaciones)
}

pub fn validar_rut(entrada: &str, ahora: &str) -> String {
    ejecutar(entrada, ahora, LIMITES_RUT, |e: EntradaRut, ahora| {
        Ok(rut::validar_rut(&e.rut, ahora)?)
    })
}

pub fn es_dia_habil(entrada: &str, ahora: &str) -> String {
    ejecutar(
        entrada,
        ahora,
        LIMITES_FERIADOS,
        |e: EntradaDiaHabil, ahora| {
            let fecha = entradas::leer_fecha(&e.fecha).map_err(invalido)?;
            let calendario = calendario(e.calendario.as_deref())?;
            Ok(feriados::es_dia_habil(fecha, calendario, ahora)?)
        },
    )
}

pub fn sumar_dias_habiles(entrada: &str, ahora: &str) -> String {
    ejecutar(entrada, ahora, LIMITES_FERIADOS, |e: EntradaSuma, ahora| {
        let fecha = entradas::leer_fecha(&e.fecha).map_err(invalido)?;
        let calendario = calendario(e.calendario.as_deref())?;
        Ok(feriados::sumar_dias_habiles(
            fecha, e.dias, calendario, ahora,
        )?)
    })
}

pub fn calcular_honorarios(entrada: &str, ahora: &str) -> String {
    ejecutar(
        entrada,
        ahora,
        LIMITES_HONORARIOS,
        |e: EntradaHonorarios, ahora| {
            let monto = entradas::leer_monto(&e.monto.texto()).map_err(invalido)?;
            let tipo_monto = e.tipo_monto.parse()?;
            let fecha_emision = entradas::leer_fecha(&e.fecha_emision).map_err(invalido)?;
            Ok(honorarios::calcular_honorarios(
                monto,
                tipo_monto,
                fecha_emision,
                ahora,
            )?)
        },
    )
}

pub fn calcular_hora_extra(entrada: &str, ahora: &str) -> String {
    ejecutar(
        entrada,
        ahora,
        LIMITES_HORA_EXTRA,
        |e: EntradaHoraExtra, ahora| {
            let sueldo = entradas::leer_monto(&e.sueldo_mensual.texto()).map_err(invalido)?;
            let jornada = entradas::leer_numero(&e.jornada_semanal.texto(), "la jornada semanal")
                .map_err(invalido)?;
            let horas = entradas::leer_numero(&e.horas_extra.texto(), "las horas extra")
                .map_err(invalido)?;
            let recargo = e
                .recargo
                .map(|recargo| entradas::leer_numero(&recargo.texto(), "el recargo"))
                .transpose()
                .map_err(invalido)?;
            let fecha = entradas::leer_fecha(&e.fecha).map_err(invalido)?;
            Ok(hora_extra::calcular_hora_extra(
                sueldo, jornada, horas, fecha, recargo, ahora,
            )?)
        },
    )
}

pub fn reajustar_por_ipc(entrada: &str, ahora: &str) -> String {
    ejecutar(
        entrada,
        ahora,
        LIMITES_REAJUSTE,
        |e: EntradaReajuste, ahora| {
            let monto = entradas::leer_monto(&e.monto.texto()).map_err(invalido)?;
            let mes_inicial = entradas::leer_mes(&e.mes_inicial).map_err(invalido)?;
            let mes_final = entradas::leer_mes(&e.mes_final).map_err(invalido)?;
            let indice_inicial =
                entradas::leer_numero(&e.indice_inicial.texto(), "el índice inicial")
                    .map_err(invalido)?;
            let indice_final = entradas::leer_numero(&e.indice_final.texto(), "el índice final")
                .map_err(invalido)?;
            let inicial = reajuste::lectura_informada(mes_inicial, indice_inicial, ahora);
            let final_ = reajuste::lectura_informada(mes_final, indice_final, ahora);
            Ok(reajuste::reajustar_con_lecturas(
                monto,
                mes_inicial,
                &inicial,
                mes_final,
                &final_,
                ahora,
            )?)
        },
    )
}

pub fn calcular_gratificacion(entrada: &str, ahora: &str) -> String {
    ejecutar(
        entrada,
        ahora,
        LIMITES_GRATIFICACION,
        |e: EntradaGratificacion, ahora| {
            let periodo = Periodo::desde_texto(
                e.remuneracion_mensual.map(|monto| monto.texto()).as_deref(),
                e.fecha.as_deref(),
                e.remuneraciones_anuales
                    .map(|monto| monto.texto())
                    .as_deref(),
                e.anio,
            )
            .map_err(invalido)?;
            Ok(gratificacion::calcular_gratificacion(periodo, ahora)?)
        },
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AHORA: &str = "2026-12-24T15:00:00Z";

    fn salida(texto: String) -> Value {
        serde_json::from_str(&texto).expect("la salida es JSON")
    }

    #[test]
    fn honorarios_devuelve_los_montos_y_las_limitaciones() {
        let respuesta = salida(calcular_honorarios(
            r#"{"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}"#,
            AHORA,
        ));
        assert_eq!(respuesta["retencion"], "122000");
        assert_eq!(respuesta["liquido"], "678000");
        assert!(respuesta["limitaciones"].is_string());
        assert!(respuesta["desglose"]["pasos"].is_array());
        assert!(respuesta.get("codigo").is_none());
    }

    #[test]
    fn los_errores_traen_codigo_y_mensaje() {
        let sin_tasa = salida(calcular_honorarios(
            r#"{"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2024-12-31"}"#,
            AHORA,
        ));
        assert_eq!(sin_tasa["codigo"], "PARAMETRO_NO_VIGENTE");
        assert!(sin_tasa["mensaje"].is_string());
        let sin_json = salida(calcular_honorarios("no es json", AHORA));
        assert_eq!(sin_json["codigo"], "PARAMETRO_INVALIDO");
        assert!(!sin_json["mensaje"].to_string().contains("no es json"));
        let sin_hora = salida(calcular_honorarios("{}", "ayer"));
        assert_eq!(sin_hora["codigo"], "PARAMETRO_INVALIDO");
    }

    #[test]
    fn el_ipc_usa_los_indices_informados() {
        let respuesta = salida(reajustar_por_ipc(
            r#"{"monto": 500000, "mes_inicial": "2025-07", "mes_final": "2026-07", "indice_inicial": 108.62, "indice_final": "112.45"}"#,
            AHORA,
        ));
        assert_eq!(respuesta["variacion_porcentual"], "3.5");
        assert_eq!(respuesta["monto_reajustado"], "517500");
        assert_eq!(respuesta["fuente"], "índice informado por quien llama");
        let invertido = salida(reajustar_por_ipc(
            r#"{"monto": 500000, "mes_inicial": "2026-07", "mes_final": "2025-07", "indice_inicial": 112.45, "indice_final": 108.62}"#,
            AHORA,
        ));
        assert_eq!(invertido["codigo"], "PARAMETRO_INVALIDO");
    }

    #[test]
    fn gratificacion_hora_extra_rut_y_dias_habiles_responden() {
        let gratificacion = salida(calcular_gratificacion(
            r#"{"remuneraciones_anuales": 12000000, "anio": 2026}"#,
            AHORA,
        ));
        assert_eq!(gratificacion["gratificacion"], "2629377");
        let hora = salida(calcular_hora_extra(
            r#"{"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 10, "fecha": "2026-06-15"}"#,
            AHORA,
        ));
        assert_eq!(hora["total"], "66667");
        let rut = salida(validar_rut(r#"{"rut": "12345678-5"}"#, AHORA));
        assert_eq!(rut["rut"], "12.345.678-5");
        let habil = salida(es_dia_habil(r#"{"fecha": "2026-12-12"}"#, AHORA));
        assert_eq!(habil["es_habil"], false);
        let suma = salida(sumar_dias_habiles(
            r#"{"fecha": "2026-12-24", "dias": 1}"#,
            AHORA,
        ));
        assert_eq!(suma["fecha_resultante"], "2026-12-28");
        let calendario = salida(es_dia_habil(
            r#"{"fecha": "2026-12-14", "calendario": "domingos"}"#,
            AHORA,
        ));
        assert_eq!(calendario["codigo"], "PARAMETRO_INVALIDO");
    }
}
