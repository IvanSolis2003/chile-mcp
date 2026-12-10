use std::str::FromStr;
use std::sync::LazyLock;

use chrono::{DateTime, Datelike, NaiveDate, Utc, Weekday};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const ARCHIVOS: [(i32, &str); 2] = [
    (2026, include_str!("../../../data/feriados/2026.json")),
    (2027, include_str!("../../../data/feriados/2027.json")),
];
const AVISO: &str = "Cálculo orientativo: no considera feriados regionales ni comunales y no constituye asesoría legal.";

static ANIOS: LazyLock<Result<Vec<Anio>, ErrorFeriado>> = LazyLock::new(|| {
    ARCHIVOS
        .iter()
        .map(|(anio, texto)| {
            serde_json::from_str(texto).map_err(|_| ErrorFeriado::DatosInvalidos(*anio))
        })
        .collect()
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TipoFeriado {
    Civil,
    Religioso,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Feriado {
    pub fecha: NaiveDate,
    pub nombre: String,
    pub tipo: TipoFeriado,
    pub irrenunciable: bool,
    pub leyes: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Anio {
    anio: i32,
    fuente: String,
    feriados: Vec<Feriado>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Calendario {
    #[default]
    LunesAViernes,
    LunesASabado,
}

impl FromStr for Calendario {
    type Err = ErrorFeriado;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim().to_lowercase().as_str() {
            "lunes_a_viernes" => Ok(Self::LunesAViernes),
            "lunes_a_sabado" => Ok(Self::LunesASabado),
            _ => Err(ErrorFeriado::ParametroInvalido(format!(
                "calendario desconocido '{texto}', usa lunes_a_viernes o lunes_a_sabado"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Motivo {
    FinDeSemana,
    Feriado,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorFeriado {
    #[error("no hay datos de feriados para el año {anio}; años disponibles: {disponibles}")]
    FechaFueraDeRango { anio: i32, disponibles: String },
    #[error("parámetro no válido: {0}")]
    ParametroInvalido(String),
    #[error("el archivo de feriados de {0} está dañado")]
    DatosInvalidos(i32),
}

impl ErrorFeriado {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::FechaFueraDeRango { .. } => "FECHA_FUERA_DE_RANGO",
            Self::ParametroInvalido(_) => "PARAMETRO_INVALIDO",
            Self::DatosInvalidos(_) => "DATOS_INVALIDOS",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ConsultaFeriado {
    pub fecha: NaiveDate,
    pub es_feriado: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feriado: Option<Feriado>,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ListaFeriados {
    pub anio: i32,
    pub feriados: Vec<Feriado>,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DiaHabil {
    pub fecha: NaiveDate,
    pub calendario: Calendario,
    pub es_habil: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo: Option<Motivo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feriado: Option<Feriado>,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
    pub aviso: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SumaDiasHabiles {
    pub fecha_inicial: NaiveDate,
    pub dias: i64,
    pub calendario: Calendario,
    pub fecha_resultante: NaiveDate,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
    pub aviso: &'static str,
}

fn datos_de(anio: i32) -> Result<&'static Anio, ErrorFeriado> {
    let anios = ANIOS.as_ref().map_err(Clone::clone)?;
    anios
        .iter()
        .find(|datos| datos.anio == anio)
        .ok_or_else(|| ErrorFeriado::FechaFueraDeRango {
            anio,
            disponibles: anios
                .iter()
                .map(|datos| datos.anio.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        })
}

fn buscar(fecha: NaiveDate) -> Result<(Option<&'static Feriado>, &'static Anio), ErrorFeriado> {
    let datos = datos_de(fecha.year())?;
    let feriado = datos.feriados.iter().find(|feriado| feriado.fecha == fecha);
    Ok((feriado, datos))
}

fn motivo_no_habil(
    fecha: NaiveDate,
    calendario: Calendario,
    feriado: Option<&Feriado>,
) -> Option<Motivo> {
    let fin_de_semana = match fecha.weekday() {
        Weekday::Sun => true,
        Weekday::Sat => calendario == Calendario::LunesAViernes,
        _ => false,
    };

    if feriado.is_some() {
        Some(Motivo::Feriado)
    } else {
        fin_de_semana.then_some(Motivo::FinDeSemana)
    }
}

pub fn es_feriado(fecha: NaiveDate, ahora: DateTime<Utc>) -> Result<ConsultaFeriado, ErrorFeriado> {
    let (feriado, datos) = buscar(fecha)?;

    Ok(ConsultaFeriado {
        fecha,
        es_feriado: feriado.is_some(),
        feriado: feriado.cloned(),
        fuente: datos.fuente.clone(),
        consultado_en: ahora,
    })
}

pub fn listar_feriados(anio: i32, ahora: DateTime<Utc>) -> Result<ListaFeriados, ErrorFeriado> {
    let datos = datos_de(anio)?;

    Ok(ListaFeriados {
        anio,
        feriados: datos.feriados.clone(),
        fuente: datos.fuente.clone(),
        consultado_en: ahora,
    })
}

pub fn es_dia_habil(
    fecha: NaiveDate,
    calendario: Calendario,
    ahora: DateTime<Utc>,
) -> Result<DiaHabil, ErrorFeriado> {
    let (feriado, datos) = buscar(fecha)?;
    let motivo = motivo_no_habil(fecha, calendario, feriado);

    Ok(DiaHabil {
        fecha,
        calendario,
        es_habil: motivo.is_none(),
        motivo,
        feriado: feriado.cloned(),
        fuente: datos.fuente.clone(),
        consultado_en: ahora,
        aviso: AVISO,
    })
}

pub fn sumar_dias_habiles(
    fecha: NaiveDate,
    dias: i64,
    calendario: Calendario,
    ahora: DateTime<Utc>,
) -> Result<SumaDiasHabiles, ErrorFeriado> {
    let (_, mut datos) = buscar(fecha)?;
    let mut actual = fecha;
    let mut pendientes = dias.unsigned_abs();

    while pendientes > 0 {
        let siguiente = if dias > 0 {
            actual.succ_opt()
        } else {
            actual.pred_opt()
        };
        actual = siguiente.ok_or_else(|| {
            ErrorFeriado::ParametroInvalido("la fecha está fuera de rango".to_string())
        })?;

        let (feriado, datos_del_dia) = buscar(actual)?;
        datos = datos_del_dia;
        if motivo_no_habil(actual, calendario, feriado).is_none() {
            pendientes -= 1;
        }
    }

    Ok(SumaDiasHabiles {
        fecha_inicial: fecha,
        dias,
        calendario,
        fecha_resultante: actual,
        fuente: datos.fuente.clone(),
        consultado_en: ahora,
        aviso: AVISO,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use Calendario::{LunesASabado, LunesAViernes};

    fn dia(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    fn ahora() -> DateTime<Utc> {
        "2026-12-08T15:00:00Z".parse().unwrap()
    }

    fn sumar(fecha: &str, dias: i64, calendario: Calendario) -> NaiveDate {
        sumar_dias_habiles(dia(fecha), dias, calendario, ahora())
            .unwrap()
            .fecha_resultante
    }

    fn motivo(fecha: &str, calendario: Calendario) -> Option<Motivo> {
        es_dia_habil(dia(fecha), calendario, ahora())
            .unwrap()
            .motivo
    }

    #[test]
    fn navidad_es_feriado_irrenunciable() {
        let consulta = es_feriado(dia("2026-12-25"), ahora()).unwrap();
        let feriado = consulta.feriado.unwrap();

        assert!(consulta.es_feriado);
        assert_eq!(feriado.nombre, "Navidad");
        assert_eq!(feriado.tipo, TipoFeriado::Religioso);
        assert!(feriado.irrenunciable);
        assert!(!consulta.fuente.is_empty());
    }

    #[test]
    fn un_dia_comun_no_es_feriado() {
        let consulta = es_feriado(dia("2026-12-09"), ahora()).unwrap();

        assert!(!consulta.es_feriado);
        assert_eq!(consulta.feriado, None);
    }

    #[test]
    fn el_sabado_depende_del_calendario() {
        assert_eq!(
            motivo("2026-12-12", LunesAViernes),
            Some(Motivo::FinDeSemana)
        );
        assert_eq!(motivo("2026-12-12", LunesASabado), None);
    }

    #[test]
    fn el_domingo_nunca_es_habil() {
        for calendario in [LunesAViernes, LunesASabado] {
            assert_eq!(motivo("2026-12-13", calendario), Some(Motivo::FinDeSemana));
        }
    }

    #[test]
    fn un_feriado_en_fin_de_semana_se_informa_como_feriado() {
        assert_eq!(motivo("2027-09-19", LunesAViernes), Some(Motivo::Feriado));
    }

    #[test]
    fn la_suma_salta_los_feriados() {
        assert_eq!(sumar("2026-12-07", 1, LunesAViernes), dia("2026-12-09"));
        assert_eq!(sumar("2026-09-17", 1, LunesAViernes), dia("2026-09-21"));
        assert_eq!(sumar("2027-09-16", 1, LunesASabado), dia("2027-09-20"));
    }

    #[test]
    fn la_suma_cruza_el_fin_de_anio() {
        assert_eq!(sumar("2026-12-31", 1, LunesAViernes), dia("2027-01-04"));
        assert_eq!(sumar("2026-12-31", 1, LunesASabado), dia("2027-01-02"));
    }

    #[test]
    fn la_suma_acepta_dias_negativos_y_cero() {
        assert_eq!(sumar("2027-01-04", -1, LunesAViernes), dia("2026-12-31"));
        assert_eq!(sumar("2026-12-09", -2, LunesAViernes), dia("2026-12-04"));
        assert_eq!(sumar("2026-12-13", 0, LunesAViernes), dia("2026-12-13"));
    }

    #[test]
    fn un_anio_sin_datos_se_informa() {
        let error = es_feriado(dia("2025-12-25"), ahora()).unwrap_err();

        assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
        assert_eq!(
            error.to_string(),
            "no hay datos de feriados para el año 2025; años disponibles: 2026, 2027"
        );
        assert!(listar_feriados(2028, ahora()).is_err());
    }

    #[test]
    fn la_suma_que_sale_de_los_datos_no_inventa_una_fecha() {
        for (fecha, dias) in [
            ("2027-12-30", 5),
            ("2026-01-02", -5),
            ("2026-01-02", i64::MIN),
        ] {
            let error = sumar_dias_habiles(dia(fecha), dias, LunesAViernes, ahora()).unwrap_err();
            assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
        }
    }

    #[test]
    fn los_datos_de_cada_anio_son_coherentes() {
        for (anio, cantidad) in [(2026, 16), (2027, 17)] {
            let feriados = listar_feriados(anio, ahora()).unwrap().feriados;
            let irrenunciables: Vec<String> = feriados
                .iter()
                .filter(|feriado| feriado.irrenunciable)
                .map(|feriado| feriado.fecha.format("%m-%d").to_string())
                .collect();

            assert_eq!(feriados.len(), cantidad);
            assert!(feriados.iter().all(|feriado| feriado.fecha.year() == anio));
            assert!(feriados.windows(2).all(|par| par[0].fecha < par[1].fecha));
            assert!(feriados.iter().all(|feriado| !feriado.leyes.is_empty()));
            assert_eq!(
                irrenunciables,
                ["01-01", "05-01", "09-18", "09-19", "12-25"]
            );
        }
    }

    #[test]
    fn interpreta_el_calendario() {
        assert_eq!("lunes_a_sabado".parse(), Ok(LunesASabado));
        assert_eq!(Calendario::default(), LunesAViernes);
        assert_eq!(
            "todos".parse::<Calendario>().unwrap_err().codigo(),
            "PARAMETRO_INVALIDO"
        );
    }
}
