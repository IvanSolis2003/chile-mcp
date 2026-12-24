use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;

pub fn leer_fecha(texto: &str) -> Result<NaiveDate, String> {
    texto
        .trim()
        .parse()
        .map_err(|_| format!("la fecha '{texto}' no tiene el formato AAAA-MM-DD"))
}

pub fn leer_numero(texto: &str, nombre: &str) -> Result<Decimal, String> {
    let limpio = texto.trim();
    Decimal::from_str(limpio)
        .or_else(|_| Decimal::from_scientific(limpio))
        .map_err(|_| format!("{nombre} '{texto}' no es un número"))
}

pub fn leer_monto(texto: &str) -> Result<Decimal, String> {
    leer_numero(texto, "el monto")
}

pub fn leer_mes(texto: &str) -> Result<NaiveDate, String> {
    let limpio = texto.trim();
    let valido = limpio.len() == 7 && limpio.as_bytes().get(4) == Some(&b'-');
    valido
        .then(|| NaiveDate::parse_from_str(&format!("{limpio}-01"), "%Y-%m-%d").ok())
        .flatten()
        .ok_or_else(|| format!("el mes '{texto}' no tiene el formato AAAA-MM"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_fechas_numeros_y_meses() {
        assert_eq!(
            leer_fecha(" 2026-12-24 "),
            Ok(NaiveDate::from_ymd_opt(2026, 12, 24).expect("fecha válida"))
        );
        assert_eq!(leer_monto("800000"), Ok(Decimal::from(800_000)));
        assert_eq!(leer_numero("1e3", "x"), Ok(Decimal::from(1000)));
        assert_eq!(
            leer_mes("2026-07"),
            Ok(NaiveDate::from_ymd_opt(2026, 7, 1).expect("fecha válida"))
        );
    }

    #[test]
    fn los_textos_mal_formados_dan_un_mensaje_claro() {
        assert!(leer_fecha("24-12-2026").is_err_and(|m| m.contains("AAAA-MM-DD")));
        assert!(leer_monto("mucho").is_err_and(|m| m.contains("el monto")));
        assert!(leer_numero("x", "las horas").is_err_and(|m| m.contains("las horas")));
        for mes in ["2026-13", "07-2026", "2026-7", "julio"] {
            assert!(leer_mes(mes).is_err(), "{mes}");
        }
    }
}
