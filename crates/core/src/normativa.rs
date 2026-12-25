use std::sync::LazyLock;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use utoipa::ToSchema;

const ARCHIVOS: [(&str, &str); 7] = [
    (
        "honorarios",
        include_str!("../../../data/normativa/honorarios.json"),
    ),
    (
        "jornada",
        include_str!("../../../data/normativa/jornada.json"),
    ),
    (
        "ingreso_minimo",
        include_str!("../../../data/normativa/ingreso_minimo.json"),
    ),
    (
        "indemnizaciones",
        include_str!("../../../data/normativa/indemnizaciones.json"),
    ),
    (
        "feriado",
        include_str!("../../../data/normativa/feriado.json"),
    ),
    (
        "permiso_circulacion",
        include_str!("../../../data/normativa/permiso_circulacion.json"),
    ),
    (
        "revision_tecnica",
        include_str!("../../../data/normativa/revision_tecnica.json"),
    ),
];

static DATOS: LazyLock<Result<Vec<ArchivoTema>, ErrorNormativa>> = LazyLock::new(|| {
    ARCHIVOS
        .iter()
        .map(|(nombre, texto)| {
            serde_json::from_str(texto).map_err(|_| ErrorNormativa::DatosInvalidos(nombre))
        })
        .collect()
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    Honorarios,
    Jornada,
    IngresoMinimo,
    Indemnizaciones,
    Feriado,
    PermisoCirculacion,
    RevisionTecnica,
}

impl Tema {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Honorarios => "honorarios",
            Self::Jornada => "jornada",
            Self::IngresoMinimo => "ingreso_minimo",
            Self::Indemnizaciones => "indemnizaciones",
            Self::Feriado => "feriado",
            Self::PermisoCirculacion => "permiso_circulacion",
            Self::RevisionTecnica => "revision_tecnica",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct ArchivoTema {
    tema: Tema,
    parametros: Vec<Parametro>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Parametro {
    pub clave: String,
    pub valor: Decimal,
    pub unidad: String,
    pub vigente_desde: Option<NaiveDate>,
    pub vigente_hasta: Option<NaiveDate>,
    pub norma: String,
    pub fuente_url: String,
    pub verificado_el: NaiveDate,
    #[serde(default)]
    pub nota: Option<String>,
}

impl Parametro {
    pub fn rige_en(&self, fecha: NaiveDate) -> bool {
        self.vigente_desde.is_none_or(|desde| desde <= fecha)
            && self.vigente_hasta.is_none_or(|hasta| fecha <= hasta)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorNormativa {
    #[error(
        "no hay un valor vigente de {tema}.{clave} para el {fecha}; datos disponibles {}",
        describir_rango(.desde, .hasta)
    )]
    NoVigente {
        tema: &'static str,
        clave: String,
        fecha: NaiveDate,
        desde: Option<NaiveDate>,
        hasta: Option<NaiveDate>,
    },
    #[error("el parámetro {tema}.{clave} no existe")]
    ParametroDesconocido { tema: &'static str, clave: String },
    #[error("el archivo de normativa {0} está dañado")]
    DatosInvalidos(&'static str),
}

impl ErrorNormativa {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::NoVigente { .. } => "PARAMETRO_NO_VIGENTE",
            Self::ParametroDesconocido { .. } => "PARAMETRO_INVALIDO",
            Self::DatosInvalidos(_) => "DATOS_INVALIDOS",
        }
    }
}

fn describir_rango(desde: &Option<NaiveDate>, hasta: &Option<NaiveDate>) -> String {
    match (desde, hasta) {
        (Some(desde), Some(hasta)) => format!("desde el {desde} hasta el {hasta}"),
        (Some(desde), None) => format!("desde el {desde} sin fecha de término"),
        (None, Some(hasta)) => format!("hasta el {hasta}"),
        (None, None) => "sin límites de fecha".to_string(),
    }
}

pub fn parametro_vigente(
    tema: Tema,
    clave: &str,
    fecha: NaiveDate,
) -> Result<&'static Parametro, ErrorNormativa> {
    let archivos = DATOS.as_ref().map_err(Clone::clone)?;
    let serie: Vec<&'static Parametro> = archivos
        .iter()
        .filter(|archivo| archivo.tema == tema)
        .flat_map(|archivo| archivo.parametros.iter())
        .filter(|parametro| parametro.clave == clave)
        .collect();
    if serie.is_empty() {
        return Err(ErrorNormativa::ParametroDesconocido {
            tema: tema.nombre(),
            clave: clave.to_string(),
        });
    }
    serie
        .iter()
        .copied()
        .find(|parametro| parametro.rige_en(fecha))
        .ok_or_else(|| ErrorNormativa::NoVigente {
            tema: tema.nombre(),
            clave: clave.to_string(),
            fecha,
            desde: if serie
                .iter()
                .any(|parametro| parametro.vigente_desde.is_none())
            {
                None
            } else {
                serie
                    .iter()
                    .filter_map(|parametro| parametro.vigente_desde)
                    .min()
            },
            hasta: if serie
                .iter()
                .any(|parametro| parametro.vigente_hasta.is_none())
            {
                None
            } else {
                serie
                    .iter()
                    .filter_map(|parametro| parametro.vigente_hasta)
                    .max()
            },
        })
}

#[cfg(test)]
pub(crate) fn todos_los_parametros() -> Vec<(Tema, &'static Parametro)> {
    DATOS
        .as_ref()
        .map(|archivos| {
            archivos
                .iter()
                .flat_map(|archivo| archivo.parametros.iter().map(|p| (archivo.tema, p)))
                .collect()
        })
        .unwrap_or_default()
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

    fn valor(tema: Tema, clave: &str, dia: &str) -> Decimal {
        parametro_vigente(tema, clave, fecha(dia))
            .expect("debe haber un parámetro vigente")
            .valor
    }

    fn validar_serie(serie: &[Parametro]) -> Result<(), String> {
        let mut ordenada: Vec<&Parametro> = serie.iter().collect();
        ordenada.sort_by_key(|parametro| parametro.vigente_desde);
        for (posicion, parametro) in ordenada.iter().enumerate() {
            if parametro.norma.trim().is_empty() {
                return Err(format!("{}: falta la norma", parametro.clave));
            }
            if !parametro.fuente_url.starts_with("https://") {
                return Err(format!("{}: falta la fuente https", parametro.clave));
            }
            if parametro.vigente_desde.is_none() && posicion > 0 {
                return Err(format!(
                    "{}: solo el primero puede no tener inicio",
                    parametro.clave
                ));
            }
            if parametro.vigente_hasta.is_none() && posicion + 1 < ordenada.len() {
                return Err(format!(
                    "{}: solo el último puede no tener término",
                    parametro.clave
                ));
            }
            if let (Some(desde), Some(hasta)) = (parametro.vigente_desde, parametro.vigente_hasta)
                && hasta < desde
            {
                return Err(format!(
                    "{}: el término es anterior al inicio",
                    parametro.clave
                ));
            }
            if let Some(siguiente) = ordenada.get(posicion + 1) {
                let esperado = parametro
                    .vigente_hasta
                    .and_then(|hasta| hasta.succ_opt())
                    .ok_or_else(|| format!("{}: no tiene término", parametro.clave))?;
                match siguiente.vigente_desde {
                    Some(desde) if desde < esperado => {
                        return Err(format!("{}: las vigencias se superponen", parametro.clave));
                    }
                    Some(desde) if desde > esperado => {
                        return Err(format!("{}: hay un vacío entre vigencias", parametro.clave));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn base(desde: Option<&str>, hasta: Option<&str>) -> Parametro {
        Parametro {
            clave: "prueba".to_string(),
            valor: decimal("1"),
            unidad: "clp".to_string(),
            vigente_desde: desde.map(fecha),
            vigente_hasta: hasta.map(fecha),
            norma: "Ley de prueba".to_string(),
            fuente_url: "https://ejemplo.cl".to_string(),
            verificado_el: fecha("2026-12-24"),
            nota: None,
        }
    }

    #[test]
    fn los_datos_incluidos_cargan_y_sus_series_son_coherentes() {
        assert!(DATOS.is_ok());
        let mut claves: Vec<(Tema, String)> = todos_los_parametros()
            .iter()
            .map(|(tema, parametro)| (*tema, parametro.clave.clone()))
            .collect();
        claves.sort_by_key(|(tema, clave)| (tema.nombre(), clave.clone()));
        claves.dedup();
        assert!(!claves.is_empty());
        for (tema, clave) in claves {
            let serie: Vec<Parametro> = todos_los_parametros()
                .into_iter()
                .filter(|(t, p)| *t == tema && p.clave == clave)
                .map(|(_, p)| p.clone())
                .collect();
            assert_eq!(validar_serie(&serie), Ok(()), "{}.{clave}", tema.nombre());
        }
    }

    #[test]
    fn cada_parametro_tiene_fuente_norma_y_unidad() {
        for (tema, parametro) in todos_los_parametros() {
            let nombre = format!("{}.{}", tema.nombre(), parametro.clave);
            assert!(
                parametro.fuente_url.starts_with("https://"),
                "{nombre}: fuente"
            );
            assert!(!parametro.norma.trim().is_empty(), "{nombre}: norma");
            assert!(!parametro.unidad.trim().is_empty(), "{nombre}: unidad");
        }
    }

    #[test]
    fn el_validador_detecta_superposiciones_vacios_y_datos_faltantes() {
        let serie = [
            base(Some("2026-01-01"), Some("2026-12-31")),
            base(Some("2027-01-01"), None),
        ];
        assert_eq!(validar_serie(&serie), Ok(()));

        let superpuestas = [
            base(Some("2026-01-01"), Some("2027-01-01")),
            base(Some("2027-01-01"), None),
        ];
        assert!(validar_serie(&superpuestas).is_err_and(|e| e.contains("superponen")));

        let con_vacio = [
            base(Some("2026-01-01"), Some("2026-12-30")),
            base(Some("2027-01-01"), None),
        ];
        assert!(validar_serie(&con_vacio).is_err_and(|e| e.contains("vacío")));

        let mut sin_fuente = base(Some("2026-01-01"), None);
        sin_fuente.fuente_url = String::new();
        assert!(validar_serie(&[sin_fuente]).is_err_and(|e| e.contains("fuente")));

        let mut sin_norma = base(Some("2026-01-01"), None);
        sin_norma.norma = "  ".to_string();
        assert!(validar_serie(&[sin_norma]).is_err_and(|e| e.contains("norma")));

        let abierta_en_medio = [
            base(Some("2026-01-01"), None),
            base(Some("2027-01-01"), None),
        ];
        assert!(validar_serie(&abierta_en_medio).is_err());
    }

    #[test]
    fn la_retencion_de_honorarios_cambia_cada_primero_de_enero() {
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2025-12-31"),
            decimal("0.145")
        );
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2026-01-01"),
            decimal("0.1525")
        );
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2026-12-31"),
            decimal("0.1525")
        );
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2027-01-01"),
            decimal("0.16")
        );
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2027-12-31"),
            decimal("0.16")
        );
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2028-01-01"),
            decimal("0.17")
        );
        assert_eq!(
            valor(Tema::Honorarios, "retencion", "2035-06-15"),
            decimal("0.17")
        );
    }

    #[test]
    fn la_jornada_baja_a_42_y_a_40_horas_en_las_fechas_de_la_ley() {
        assert_eq!(
            valor(Tema::Jornada, "horas_semanales", "2024-04-26"),
            decimal("44")
        );
        assert_eq!(
            valor(Tema::Jornada, "horas_semanales", "2026-04-25"),
            decimal("44")
        );
        assert_eq!(
            valor(Tema::Jornada, "horas_semanales", "2026-04-26"),
            decimal("42")
        );
        assert_eq!(
            valor(Tema::Jornada, "horas_semanales", "2028-04-25"),
            decimal("42")
        );
        assert_eq!(
            valor(Tema::Jornada, "horas_semanales", "2028-04-26"),
            decimal("40")
        );
    }

    #[test]
    fn el_ingreso_minimo_solo_existe_en_2026_y_no_se_estima_para_2027() {
        assert_eq!(
            valor(Tema::IngresoMinimo, "mensual_18_a_65", "2026-05-01"),
            decimal("553553")
        );
        assert_eq!(
            valor(Tema::IngresoMinimo, "mensual_18_a_65", "2026-12-31"),
            decimal("553553")
        );
        assert!(
            parametro_vigente(Tema::IngresoMinimo, "mensual_18_a_65", fecha("2026-04-30")).is_err()
        );
        let error = parametro_vigente(Tema::IngresoMinimo, "mensual_18_a_65", fecha("2027-01-01"))
            .expect_err("no hay ingreso mínimo para 2027");
        assert_eq!(error.codigo(), "PARAMETRO_NO_VIGENTE");
    }

    #[test]
    fn los_topes_sin_fecha_de_inicio_rigen_en_cualquier_fecha() {
        assert_eq!(
            valor(
                Tema::IngresoMinimo,
                "tope_gratificacion_ingresos_minimos",
                "2026-12-24"
            ),
            decimal("4.75")
        );
        assert_eq!(
            valor(Tema::Indemnizaciones, "tope_base_uf", "2026-12-24"),
            decimal("90")
        );
        assert_eq!(
            valor(Tema::Indemnizaciones, "tope_base_uf", "2040-01-01"),
            decimal("90")
        );
    }

    #[test]
    fn el_error_de_fecha_sin_parametro_informa_el_rango_disponible() {
        let error = parametro_vigente(Tema::Honorarios, "retencion", fecha("2024-12-31"))
            .expect_err("no hay tasa para 2024");
        assert_eq!(error.codigo(), "PARAMETRO_NO_VIGENTE");
        assert_eq!(
            error,
            ErrorNormativa::NoVigente {
                tema: "honorarios",
                clave: "retencion".to_string(),
                fecha: fecha("2024-12-31"),
                desde: Some(fecha("2025-01-01")),
                hasta: None,
            }
        );
        assert_eq!(
            error.to_string(),
            "no hay un valor vigente de honorarios.retencion para el 2024-12-31; datos disponibles desde el 2025-01-01 sin fecha de término"
        );
    }

    #[test]
    fn el_error_de_rango_cerrado_informa_inicio_y_termino() {
        let error = parametro_vigente(Tema::IngresoMinimo, "mensual_18_a_65", fecha("2027-01-01"))
            .expect_err("no hay ingreso mínimo para 2027");
        assert!(
            error
                .to_string()
                .contains("desde el 2026-05-01 hasta el 2026-12-31")
        );
    }

    #[test]
    fn una_clave_inexistente_es_un_parametro_invalido() {
        let error = parametro_vigente(Tema::Jornada, "no_existe", fecha("2026-12-24"))
            .expect_err("la clave no existe");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
        assert_eq!(
            error.to_string(),
            "el parámetro jornada.no_existe no existe"
        );
    }

    #[test]
    fn una_clave_de_otro_tema_no_se_mezcla() {
        assert!(
            parametro_vigente(Tema::Honorarios, "horas_semanales", fecha("2026-12-24")).is_err()
        );
    }
}
