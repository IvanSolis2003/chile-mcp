use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::ErrorCalculo;
use crate::desglose::ParametroUsado;
use crate::normativa::{ErrorNormativa, Tema, parametro_vigente};

const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

const AVISO: &str = "El calendario indica el mes en que corresponde renovar la revisión técnica según el último dígito de la patente. Manda la fecha de vencimiento del certificado de revisión técnica vigente.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ConsultaMesRevision {
    pub ultimo_digito: u8,
    pub mes: u32,
    pub nombre_mes: &'static str,
    pub fecha_consulta: NaiveDate,
    pub en_el_mes_asignado: bool,
    pub proximo_turno_desde: NaiveDate,
    pub proximo_turno_hasta: NaiveDate,
    pub aviso: &'static str,
    pub parametro: ParametroUsado,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn fuera_de_rango() -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido(
        "la fecha está fuera del rango que se puede calcular".to_string(),
    )
}

pub fn leer_digito(texto: &str) -> Result<u8, ErrorCalculo> {
    let texto = texto.trim();
    let mut caracteres = texto.chars();
    match (caracteres.next(), caracteres.next()) {
        (Some(digito), None) if digito.is_ascii_digit() => digito
            .to_digit(10)
            .and_then(|valor| u8::try_from(valor).ok())
            .ok_or_else(|| digito_invalido(texto)),
        _ => Err(digito_invalido(texto)),
    }
}

fn digito_invalido(texto: &str) -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido(format!(
        "el último dígito de la patente debe ser un número de 0 a 9, no '{texto}'"
    ))
}

pub fn consultar_mes_revision(
    ultimo_digito: u8,
    fecha: NaiveDate,
    ahora: DateTime<Utc>,
) -> Result<ConsultaMesRevision, ErrorCalculo> {
    if ultimo_digito > 9 {
        return Err(digito_invalido(&ultimo_digito.to_string()));
    }
    let parametro = parametro_vigente(
        Tema::RevisionTecnica,
        &format!("mes_digito_{ultimo_digito}"),
        fecha,
    )?;
    let mes = parametro
        .valor
        .to_u32()
        .filter(|mes| (1..=12).contains(mes))
        .ok_or(ErrorCalculo::Normativa(ErrorNormativa::DatosInvalidos(
            "revision_tecnica",
        )))?;
    let nombre_mes = usize::try_from(mes - 1)
        .ok()
        .and_then(|posicion| MESES.get(posicion))
        .ok_or(ErrorCalculo::Normativa(ErrorNormativa::DatosInvalidos(
            "revision_tecnica",
        )))?;

    let anio = if fecha.month() <= mes {
        fecha.year()
    } else {
        fecha.year().checked_add(1).ok_or_else(fuera_de_rango)?
    };
    let desde = NaiveDate::from_ymd_opt(anio, mes, 1).ok_or_else(fuera_de_rango)?;
    let (anio_siguiente, mes_siguiente) = if mes == 12 {
        (anio.checked_add(1).ok_or_else(fuera_de_rango)?, 1)
    } else {
        (anio, mes + 1)
    };
    let hasta = NaiveDate::from_ymd_opt(anio_siguiente, mes_siguiente, 1)
        .and_then(|primero| primero.pred_opt())
        .ok_or_else(fuera_de_rango)?;

    Ok(ConsultaMesRevision {
        ultimo_digito,
        mes,
        nombre_mes,
        fecha_consulta: fecha,
        en_el_mes_asignado: fecha.year() == anio && fecha.month() == mes,
        proximo_turno_desde: desde,
        proximo_turno_hasta: hasta,
        aviso: AVISO,
        parametro: ParametroUsado::de(Tema::RevisionTecnica, parametro),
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

    fn consultar(digito: u8, dia: &str) -> ConsultaMesRevision {
        consultar_mes_revision(digito, fecha(dia), Utc::now()).expect("consulta")
    }

    #[test]
    fn cada_digito_tiene_su_mes_del_calendario() {
        let esperado = [
            (9, "enero"),
            (0, "febrero"),
            (1, "abril"),
            (2, "mayo"),
            (3, "junio"),
            (4, "julio"),
            (5, "agosto"),
            (6, "septiembre"),
            (7, "octubre"),
            (8, "noviembre"),
        ];
        for (digito, mes) in esperado {
            let consulta = consultar(digito, "2026-12-24");
            assert_eq!(consulta.nombre_mes, mes, "dígito {digito}");
            assert!(consulta.fuente.starts_with("https://"));
        }
    }

    #[test]
    fn marzo_y_diciembre_no_tienen_digito_asignado() {
        for digito in 0..=9 {
            let consulta = consultar(digito, "2026-06-15");
            assert!(![3, 12].contains(&consulta.mes), "dígito {digito}");
        }
    }

    #[test]
    fn dentro_del_mes_asignado_el_turno_es_el_mes_en_curso() {
        let consulta = consultar(1, "2026-04-10");
        assert!(consulta.en_el_mes_asignado);
        assert_eq!(consulta.proximo_turno_desde, fecha("2026-04-01"));
        assert_eq!(consulta.proximo_turno_hasta, fecha("2026-04-30"));
    }

    #[test]
    fn despues_del_mes_asignado_el_turno_pasa_al_anio_siguiente() {
        let consulta = consultar(9, "2026-12-24");
        assert!(!consulta.en_el_mes_asignado);
        assert_eq!(consulta.mes, 1);
        assert_eq!(consulta.proximo_turno_desde, fecha("2027-01-01"));
        assert_eq!(consulta.proximo_turno_hasta, fecha("2027-01-31"));

        let noviembre = consultar(8, "2026-12-24");
        assert_eq!(noviembre.proximo_turno_desde, fecha("2027-11-01"));
        assert_eq!(noviembre.proximo_turno_hasta, fecha("2027-11-30"));
    }

    #[test]
    fn antes_del_mes_asignado_el_turno_es_de_este_anio() {
        let consulta = consultar(4, "2026-01-05");
        assert!(!consulta.en_el_mes_asignado);
        assert_eq!(consulta.proximo_turno_desde, fecha("2026-07-01"));
        assert_eq!(consulta.proximo_turno_hasta, fecha("2026-07-31"));
    }

    #[test]
    fn febrero_de_un_anio_bisiesto_termina_el_29() {
        let consulta = consultar(0, "2027-12-24");
        assert_eq!(consulta.proximo_turno_desde, fecha("2028-02-01"));
        assert_eq!(consulta.proximo_turno_hasta, fecha("2028-02-29"));
    }

    #[test]
    fn el_aviso_dice_que_manda_el_vencimiento_del_certificado() {
        let consulta = consultar(5, "2026-12-24");
        assert!(consulta.aviso.contains("vencimiento del certificado"));
        assert_eq!(consulta.parametro.nombre, "revision_tecnica.mes_digito_5");
    }

    #[test]
    fn el_digito_se_lee_como_un_solo_caracter_numerico() {
        assert_eq!(leer_digito("7").expect("dígito"), 7);
        assert_eq!(leer_digito(" 0 ").expect("dígito"), 0);
        for texto in ["", "10", "a", "-1", "7.0", "٣"] {
            let error = leer_digito(texto).expect_err("no es un dígito");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{texto}");
        }
    }

    #[test]
    fn un_digito_mayor_que_nueve_se_rechaza() {
        let error =
            consultar_mes_revision(10, fecha("2026-12-24"), Utc::now()).expect_err("no existe");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }
}
