use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::normativa::{Parametro, Tema};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Paso {
    pub concepto: String,
    pub formula: String,
    pub valor: Decimal,
    pub unidad: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ParametroUsado {
    pub nombre: String,
    pub valor: Decimal,
    pub unidad: String,
    pub norma: String,
    pub fuente_url: String,
    pub vigente_desde: Option<NaiveDate>,
    pub vigente_hasta: Option<NaiveDate>,
}

impl ParametroUsado {
    pub fn de(tema: Tema, parametro: &Parametro) -> Self {
        Self {
            nombre: format!("{}.{}", tema.nombre(), parametro.clave),
            valor: parametro.valor,
            unidad: parametro.unidad.clone(),
            norma: parametro.norma.clone(),
            fuente_url: parametro.fuente_url.clone(),
            vigente_desde: parametro.vigente_desde,
            vigente_hasta: parametro.vigente_hasta,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Desglose {
    pub pasos: Vec<Paso>,
    pub parametros_usados: Vec<ParametroUsado>,
    pub supuestos: Vec<String>,
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::normativa::parametro_vigente;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().expect("fecha de prueba válida")
    }

    #[test]
    fn el_parametro_usado_copia_la_norma_la_fuente_y_la_vigencia() {
        let parametro = parametro_vigente(Tema::Honorarios, "retencion", fecha("2027-03-01"))
            .expect("hay tasa para 2027");
        let usado = ParametroUsado::de(Tema::Honorarios, parametro);
        assert_eq!(usado.nombre, "honorarios.retencion");
        assert_eq!(usado.valor, "0.16".parse::<Decimal>().expect("decimal"));
        assert_eq!(usado.norma, "Ley 21.133");
        assert!(usado.fuente_url.starts_with("https://"));
        assert_eq!(usado.vigente_desde, Some(fecha("2027-01-01")));
        assert_eq!(usado.vigente_hasta, Some(fecha("2027-12-31")));
    }

    #[test]
    fn el_desglose_se_serializa_con_pasos_parametros_y_supuestos() {
        let parametro = parametro_vigente(Tema::Jornada, "horas_semanales", fecha("2026-06-01"))
            .expect("hay jornada para 2026");
        let desglose = Desglose {
            pasos: vec![Paso {
                concepto: "Retención".to_string(),
                formula: "bruto x tasa".to_string(),
                valor: "122000".parse::<Decimal>().expect("decimal"),
                unidad: "clp".to_string(),
            }],
            parametros_usados: vec![ParametroUsado::de(Tema::Jornada, parametro)],
            supuestos: vec!["Sueldo mensual".to_string()],
        };
        let json = serde_json::to_value(&desglose).expect("serializa");
        assert_eq!(json["pasos"][0]["valor"], "122000");
        assert_eq!(json["pasos"][0]["unidad"], "clp");
        assert_eq!(
            json["parametros_usados"][0]["nombre"],
            "jornada.horas_semanales"
        );
        assert_eq!(json["parametros_usados"][0]["valor"], "42");
        assert_eq!(json["supuestos"][0], "Sueldo mensual");
    }

    #[test]
    fn un_desglose_vacio_tiene_las_tres_listas() {
        let json = serde_json::to_value(Desglose::default()).expect("serializa");
        assert_eq!(json["pasos"], serde_json::json!([]));
        assert_eq!(json["parametros_usados"], serde_json::json!([]));
        assert_eq!(json["supuestos"], serde_json::json!([]));
    }
}
