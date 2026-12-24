use std::str::FromStr;

use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::feriados::{self, Calendario, ErrorFeriado, Motivo};

const MAXIMO_TITULO: usize = 200;
const MAXIMO_DESCRIPCION: usize = 2000;
const MAXIMO_DIAS_AVISO: i64 = 30;
const MAXIMO_OCTETOS_POR_LINEA: usize = 75;
const FUENTE_SIN_AJUSTE: &str = "generado por chile-mcp (RFC 5545)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ajuste {
    Ninguno,
    HabilAnterior,
    HabilSiguiente,
}

impl FromStr for Ajuste {
    type Err = ErrorFeriado;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim().to_lowercase().as_str() {
            "ninguno" => Ok(Self::Ninguno),
            "habil_anterior" => Ok(Self::HabilAnterior),
            "habil_siguiente" => Ok(Self::HabilSiguiente),
            _ => Err(ErrorFeriado::ParametroInvalido(format!(
                "ajuste desconocido '{texto}', usa ninguno, habil_anterior o habil_siguiente"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Recordatorio {
    pub fecha_original: NaiveDate,
    pub fecha_final: NaiveDate,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_del_ajuste: Option<Motivo>,
    pub fecha_aviso: NaiveDate,
    pub contenido_ics: String,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn invalido(mensaje: &str) -> ErrorFeriado {
    ErrorFeriado::ParametroInvalido(mensaje.to_string())
}

fn escapar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut caracteres = texto.chars().peekable();
    while let Some(caracter) = caracteres.next() {
        match caracter {
            '\\' => salida.push_str("\\\\"),
            ';' => salida.push_str("\\;"),
            ',' => salida.push_str("\\,"),
            '\r' => {
                if caracteres.peek() == Some(&'\n') {
                    caracteres.next();
                }
                salida.push_str("\\n");
            }
            '\n' => salida.push_str("\\n"),
            '\t' => salida.push(caracter),
            otro if otro.is_control() => {}
            otro => salida.push(otro),
        }
    }

    salida
}

fn plegar(linea: &str) -> String {
    let mut salida = String::with_capacity(linea.len() + linea.len() / 70 * 3);
    let mut octetos = 0;
    for caracter in linea.chars() {
        let largo = caracter.len_utf8();
        if octetos + largo > MAXIMO_OCTETOS_POR_LINEA {
            salida.push_str("\r\n ");
            octetos = 1;
        }
        salida.push(caracter);
        octetos += largo;
    }

    salida
}

fn identificador(titulo: &str, fecha: NaiveDate) -> String {
    let mut huella: u64 = 0xcbf2_9ce4_8422_2325;
    for octeto in format!("{titulo}\n{fecha}").bytes() {
        huella ^= u64::from(octeto);
        huella = huella.wrapping_mul(0x0000_0100_0000_01b3);
    }

    format!("{huella:016x}@chile-mcp")
}

fn disparo(dias_aviso: i64) -> String {
    match dias_aviso {
        0 => "PT9H".to_string(),
        1 => "-PT15H".to_string(),
        dias => format!("-P{}DT15H", dias - 1),
    }
}

fn armar_ics(
    titulo: &str,
    descripcion: Option<&str>,
    fecha_final: NaiveDate,
    fecha_original: NaiveDate,
    dias_aviso: i64,
    ahora: DateTime<Utc>,
) -> Result<String, ErrorFeriado> {
    let fin = fecha_final
        .succ_opt()
        .ok_or_else(|| invalido("la fecha está fuera de rango"))?;
    let titulo_escapado = escapar(titulo);
    let mut lineas = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//chile-mcp//crear_recordatorio//ES".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:{}", identificador(titulo, fecha_original)),
        format!("DTSTAMP:{}", ahora.format("%Y%m%dT%H%M%SZ")),
        format!("DTSTART;VALUE=DATE:{}", fecha_final.format("%Y%m%d")),
        format!("DTEND;VALUE=DATE:{}", fin.format("%Y%m%d")),
        format!("SUMMARY:{titulo_escapado}"),
    ];
    if let Some(descripcion) = descripcion {
        lineas.push(format!("DESCRIPTION:{}", escapar(descripcion)));
    }
    lineas.extend([
        "BEGIN:VALARM".to_string(),
        "ACTION:DISPLAY".to_string(),
        format!("DESCRIPTION:{titulo_escapado}"),
        format!("TRIGGER:{}", disparo(dias_aviso)),
        "END:VALARM".to_string(),
        "END:VEVENT".to_string(),
        "END:VCALENDAR".to_string(),
    ]);

    Ok(lineas
        .iter()
        .map(|linea| format!("{}\r\n", plegar(linea)))
        .collect())
}

pub fn crear_recordatorio(
    titulo: &str,
    fecha: NaiveDate,
    dias_aviso: i64,
    ajuste: Ajuste,
    descripcion: Option<&str>,
    ahora: DateTime<Utc>,
) -> Result<Recordatorio, ErrorFeriado> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(invalido("el título no puede estar vacío"));
    }
    if titulo.chars().count() > MAXIMO_TITULO {
        return Err(invalido("el título puede tener hasta 200 caracteres"));
    }
    let descripcion = descripcion.map(str::trim).filter(|texto| !texto.is_empty());
    if descripcion.is_some_and(|texto| texto.chars().count() > MAXIMO_DESCRIPCION) {
        return Err(invalido("la descripción puede tener hasta 2000 caracteres"));
    }
    if !(0..=MAXIMO_DIAS_AVISO).contains(&dias_aviso) {
        return Err(invalido("dias_aviso debe estar entre 0 y 30"));
    }

    let (fecha_final, motivo, fuente) = match ajuste {
        Ajuste::Ninguno => (fecha, None, FUENTE_SIN_AJUSTE.to_string()),
        Ajuste::HabilAnterior | Ajuste::HabilSiguiente => {
            let dia = feriados::es_dia_habil(fecha, Calendario::default(), ahora)?;
            if dia.es_habil {
                (fecha, None, dia.fuente)
            } else {
                let paso = if ajuste == Ajuste::HabilAnterior {
                    -1
                } else {
                    1
                };
                let suma = feriados::sumar_dias_habiles(fecha, paso, Calendario::default(), ahora)?;
                (suma.fecha_resultante, dia.motivo, suma.fuente)
            }
        }
    };
    let fecha_aviso = fecha_final
        .checked_sub_days(Days::new(dias_aviso.unsigned_abs()))
        .ok_or_else(|| invalido("la fecha está fuera de rango"))?;
    let contenido_ics = armar_ics(titulo, descripcion, fecha_final, fecha, dias_aviso, ahora)?;

    Ok(Recordatorio {
        fecha_original: fecha,
        fecha_final,
        motivo_del_ajuste: motivo,
        fecha_aviso,
        contenido_ics,
        fuente,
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

    fn crear(texto: &str, ajuste: Ajuste) -> Recordatorio {
        crear_recordatorio("Pagar IVA", fecha(texto), 3, ajuste, None, ahora()).unwrap()
    }

    fn codigo(resultado: Result<Recordatorio, ErrorFeriado>) -> &'static str {
        resultado.unwrap_err().codigo()
    }

    #[test]
    fn un_dia_habil_queda_igual_y_arma_un_evento_de_dia_completo() {
        let recordatorio = crear("2026-12-23", Ajuste::HabilSiguiente);
        assert_eq!(recordatorio.fecha_final, fecha("2026-12-23"));
        assert_eq!(recordatorio.motivo_del_ajuste, None);
        assert_eq!(recordatorio.fecha_aviso, fecha("2026-12-20"));
        let ics = &recordatorio.contenido_ics;
        assert!(ics.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
        assert!(ics.ends_with("END:VEVENT\r\nEND:VCALENDAR\r\n"));
        assert!(ics.contains("\r\nDTSTAMP:20261224T150000Z\r\n"));
        assert!(ics.contains("\r\nDTSTART;VALUE=DATE:20261223\r\n"));
        assert!(ics.contains("\r\nDTEND;VALUE=DATE:20261224\r\n"));
        assert!(ics.contains("\r\nSUMMARY:Pagar IVA\r\n"));
        assert!(ics.contains("\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Pagar IVA\r\nTRIGGER:-P2DT15H\r\nEND:VALARM\r\n"));
        assert!(!ics.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn una_fecha_en_feriado_se_mueve_al_dia_habil_anterior_o_siguiente() {
        let anterior = crear("2026-12-25", Ajuste::HabilAnterior);
        assert_eq!(anterior.fecha_original, fecha("2026-12-25"));
        assert_eq!(anterior.fecha_final, fecha("2026-12-24"));
        assert_eq!(anterior.motivo_del_ajuste, Some(Motivo::Feriado));
        assert!(
            anterior
                .contenido_ics
                .contains("DTSTART;VALUE=DATE:20261224")
        );
        let siguiente = crear("2026-12-25", Ajuste::HabilSiguiente);
        assert_eq!(siguiente.fecha_final, fecha("2026-12-28"));
        assert_eq!(siguiente.motivo_del_ajuste, Some(Motivo::Feriado));
    }

    #[test]
    fn una_fecha_en_fin_de_semana_se_mueve_al_dia_habil() {
        let sabado = crear("2026-12-12", Ajuste::HabilAnterior);
        assert_eq!(sabado.fecha_final, fecha("2026-12-11"));
        assert_eq!(sabado.motivo_del_ajuste, Some(Motivo::FinDeSemana));
        let domingo = crear("2026-12-13", Ajuste::HabilSiguiente);
        assert_eq!(domingo.fecha_final, fecha("2026-12-14"));
        assert_eq!(domingo.motivo_del_ajuste, Some(Motivo::FinDeSemana));
    }

    #[test]
    fn sin_ajuste_la_fecha_no_se_mueve_ni_consulta_feriados() {
        let feriado = crear("2026-12-25", Ajuste::Ninguno);
        assert_eq!(feriado.fecha_final, fecha("2026-12-25"));
        assert_eq!(feriado.motivo_del_ajuste, None);
        assert_eq!(feriado.fuente, FUENTE_SIN_AJUSTE);
        let sin_datos = crear("2030-05-15", Ajuste::Ninguno);
        assert_eq!(sin_datos.fecha_final, fecha("2030-05-15"));
    }

    #[test]
    fn el_ajuste_cruza_el_cambio_de_anio() {
        let anterior = crear("2027-01-01", Ajuste::HabilAnterior);
        assert_eq!(anterior.fecha_final, fecha("2026-12-31"));
        assert!(
            anterior
                .contenido_ics
                .contains("DTSTART;VALUE=DATE:20261231\r\nDTEND;VALUE=DATE:20270101")
        );
        let siguiente = crear("2027-01-01", Ajuste::HabilSiguiente);
        assert_eq!(siguiente.fecha_final, fecha("2027-01-04"));
        let con_aviso = crear_recordatorio(
            "Renovar",
            fecha("2027-01-05"),
            7,
            Ajuste::Ninguno,
            None,
            ahora(),
        )
        .unwrap();
        assert_eq!(con_aviso.fecha_aviso, fecha("2026-12-29"));
    }

    #[test]
    fn sin_datos_de_feriados_el_ajuste_responde_fecha_fuera_de_rango() {
        for ajuste in [Ajuste::HabilAnterior, Ajuste::HabilSiguiente] {
            let resultado =
                crear_recordatorio("Pagar", fecha("2030-05-15"), 1, ajuste, None, ahora());
            assert_eq!(codigo(resultado), "FECHA_FUERA_DE_RANGO");
        }
        let hacia_atras = crear_recordatorio(
            "Pagar",
            fecha("2026-01-01"),
            1,
            Ajuste::HabilAnterior,
            None,
            ahora(),
        );
        assert_eq!(codigo(hacia_atras), "FECHA_FUERA_DE_RANGO");
    }

    #[test]
    fn el_texto_se_escapa_segun_rfc_5545() {
        let recordatorio = crear_recordatorio(
            "Pagar IVA, F29; mes\\final",
            fecha("2026-12-23"),
            0,
            Ajuste::Ninguno,
            Some("línea 1\nlínea 2\r\nlínea 3\rfin, con coma; y punto y coma"),
            ahora(),
        )
        .unwrap();
        let ics = recordatorio.contenido_ics;
        assert!(ics.contains("\r\nSUMMARY:Pagar IVA\\, F29\\; mes\\\\final\r\n"));
        assert!(ics.contains(
            "\r\nDESCRIPTION:línea 1\\nlínea 2\\nlínea 3\\nfin\\, con coma\\; y punto y coma\r\n"
        ));
        assert_eq!(ics.matches("\r\n").count(), ics.matches('\n').count());
        assert!(ics.contains("TRIGGER:PT9H"));
    }

    #[test]
    fn un_titulo_con_saltos_de_linea_no_rompe_el_archivo() {
        let recordatorio = crear_recordatorio(
            "Primera\nEND:VEVENT\nsegunda",
            fecha("2026-12-23"),
            1,
            Ajuste::Ninguno,
            None,
            ahora(),
        )
        .unwrap();
        let ics = recordatorio.contenido_ics;
        assert!(ics.contains("\r\nSUMMARY:Primera\\nEND:VEVENT\\nsegunda\r\n"));
        let cierres = ics.split("\r\n").filter(|linea| *linea == "END:VEVENT");
        assert_eq!(cierres.count(), 1);
    }

    #[test]
    fn las_lineas_largas_se_pliegan_a_75_octetos_sin_cortar_caracteres() {
        let titulo = "áéíóú".repeat(40);
        let recordatorio = crear_recordatorio(
            &titulo,
            fecha("2026-12-23"),
            1,
            Ajuste::Ninguno,
            None,
            ahora(),
        )
        .unwrap();
        let ics = recordatorio.contenido_ics;
        for linea in ics.split("\r\n") {
            assert!(linea.len() <= 75, "{} octetos: {linea}", linea.len());
        }
        let desplegado = ics.replace("\r\n ", "");
        assert!(desplegado.contains(&format!("\r\nSUMMARY:{titulo}\r\n")));
    }

    #[test]
    fn el_identificador_es_estable_para_el_mismo_evento() {
        let uid = |ics: &str| {
            ics.lines()
                .find(|linea| linea.starts_with("UID:"))
                .unwrap()
                .to_string()
        };
        let primero = crear("2026-12-25", Ajuste::HabilAnterior);
        let otra_hora = crear_recordatorio(
            "Pagar IVA",
            fecha("2026-12-25"),
            10,
            Ajuste::HabilSiguiente,
            Some("otra descripción"),
            ahora() + chrono::Duration::days(2),
        )
        .unwrap();
        assert_eq!(uid(&primero.contenido_ics), uid(&otra_hora.contenido_ics));
        assert!(uid(&primero.contenido_ics).ends_with("@chile-mcp"));
        let otro_titulo = crear_recordatorio(
            "Pagar F29",
            fecha("2026-12-25"),
            3,
            Ajuste::HabilAnterior,
            None,
            ahora(),
        )
        .unwrap();
        assert_ne!(uid(&primero.contenido_ics), uid(&otro_titulo.contenido_ics));
        let otra_fecha = crear("2026-12-26", Ajuste::HabilAnterior);
        assert_ne!(uid(&primero.contenido_ics), uid(&otra_fecha.contenido_ics));
    }

    #[test]
    fn la_alarma_suena_a_las_nueve_del_dia_del_aviso() {
        assert_eq!(disparo(0), "PT9H");
        assert_eq!(disparo(1), "-PT15H");
        assert_eq!(disparo(2), "-P1DT15H");
        assert_eq!(disparo(30), "-P29DT15H");
    }

    #[test]
    fn rechaza_parametros_no_validos() {
        let con = |titulo: &str, dias: i64, descripcion: Option<&str>| {
            crear_recordatorio(
                titulo,
                fecha("2026-12-23"),
                dias,
                Ajuste::Ninguno,
                descripcion,
                ahora(),
            )
        };
        assert_eq!(codigo(con("", 1, None)), "PARAMETRO_INVALIDO");
        assert_eq!(codigo(con("   \n ", 1, None)), "PARAMETRO_INVALIDO");
        assert_eq!(codigo(con(&"a".repeat(201), 1, None)), "PARAMETRO_INVALIDO");
        assert!(con(&"a".repeat(200), 1, None).is_ok());
        assert_eq!(codigo(con("x", -1, None)), "PARAMETRO_INVALIDO");
        assert_eq!(codigo(con("x", 31, None)), "PARAMETRO_INVALIDO");
        assert!(con("x", 30, None).is_ok());
        assert_eq!(
            codigo(con("x", 1, Some(&"a".repeat(2001)))),
            "PARAMETRO_INVALIDO"
        );
        assert!(
            !con("x", 1, Some("  "))
                .unwrap()
                .contenido_ics
                .contains("\r\nDESCRIPTION:\r\n")
        );
        assert_eq!(
            "mañana".parse::<Ajuste>().unwrap_err().codigo(),
            "PARAMETRO_INVALIDO"
        );
        assert_eq!(
            " HABIL_ANTERIOR ".parse::<Ajuste>(),
            Ok(Ajuste::HabilAnterior)
        );
    }
}
