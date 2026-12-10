use std::str::FromStr;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::feriados::{
    self, Calendario, ConsultaFeriado, DiaHabil, ErrorFeriado, ListaFeriados, SumaDiasHabiles,
};
use crate::indicadores::{
    self, Conversion, ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Unidad, ValorIndicador,
};
use crate::metricas::Metricas;
use crate::rut::{self, ErrorRut, ValidacionRut};
use crate::territorio::{self, BusquedaComunas, ErrorTerritorio, ListaComunas};

const FUENTE_EXTERNA: &str = "banco_central";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Fallo {
    pub codigo: &'static str,
    pub mensaje: String,
}

impl Fallo {
    pub fn parametro_invalido(mensaje: impl Into<String>) -> Self {
        Self {
            codigo: "PARAMETRO_INVALIDO",
            mensaje: mensaje.into(),
        }
    }
}

impl From<ErrorRut> for Fallo {
    fn from(error: ErrorRut) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

impl From<ErrorIndicador> for Fallo {
    fn from(error: ErrorIndicador) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

impl From<ErrorFeriado> for Fallo {
    fn from(error: ErrorFeriado) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

impl From<ErrorTerritorio> for Fallo {
    fn from(error: ErrorTerritorio) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
        }
    }
}

fn leer_fecha(texto: &str) -> Result<NaiveDate, Fallo> {
    texto.trim().parse().map_err(|_| {
        Fallo::parametro_invalido(format!("la fecha '{texto}' no tiene el formato AAAA-MM-DD"))
    })
}

fn leer_monto(texto: &str) -> Result<Decimal, Fallo> {
    let limpio = texto.trim();
    Decimal::from_str(limpio)
        .or_else(|_| Decimal::from_scientific(limpio))
        .map_err(|_| Fallo::parametro_invalido(format!("el monto '{texto}' no es un número")))
}

fn leer_calendario(texto: Option<&str>) -> Result<Calendario, Fallo> {
    Ok(texto.map_or(Ok(Calendario::default()), Calendario::from_str)?)
}

struct FuenteMedida<'a, F> {
    fuente: &'a F,
    metricas: &'a Metricas,
}

impl<F: FuenteIndicadores> FuenteIndicadores for FuenteMedida<'_, F> {
    async fn leer(
        &self,
        indicador: Indicador,
        fecha: Option<NaiveDate>,
        hoy: NaiveDate,
    ) -> Result<Lectura, ErrorIndicador> {
        let lectura = self.fuente.leer(indicador, fecha, hoy).await;
        let resultado = match &lectura {
            Ok(lectura) if lectura.aviso.is_some() => "respaldo",
            Ok(lectura) if lectura.dato_en_cache => "cache",
            Ok(_) => "en_vivo",
            Err(ErrorIndicador::FuenteNoDisponible(_)) => "error",
            Err(_) => "sin_dato",
        };
        self.metricas.registrar_fuente(FUENTE_EXTERNA, resultado);
        lectura
    }
}

#[derive(Debug)]
pub struct Consultas<F> {
    fuente: F,
    metricas: Metricas,
}

impl<F: FuenteIndicadores> Consultas<F> {
    pub fn nuevas(fuente: F) -> Self {
        Self {
            fuente,
            metricas: Metricas::default(),
        }
    }

    pub fn metricas(&self) -> &Metricas {
        &self.metricas
    }

    fn medida(&self) -> FuenteMedida<'_, F> {
        FuenteMedida {
            fuente: &self.fuente,
            metricas: &self.metricas,
        }
    }

    fn registrar<T>(
        &self,
        herramienta: &'static str,
        resultado: Result<T, Fallo>,
    ) -> Result<T, Fallo> {
        let estado = resultado
            .as_ref()
            .map_or_else(|fallo| fallo.codigo, |_| "ok");
        self.metricas.registrar_consulta(herramienta, estado);
        tracing::info!(herramienta, resultado = estado, "consulta");
        resultado
    }

    pub fn validar_rut(&self, texto: &str) -> Result<ValidacionRut, Fallo> {
        if let Ok(rut) = rut::validar(texto) {
            tracing::info!(rut = %rut.enmascarado(), "validación de RUT");
        }
        self.registrar(
            "validar_rut",
            rut::validar_rut(texto, Utc::now()).map_err(Fallo::from),
        )
    }

    pub async fn obtener_indicador(
        &self,
        indicador: &str,
        fecha: Option<&str>,
    ) -> Result<ValorIndicador, Fallo> {
        let resultado = async {
            let fecha = fecha.map(leer_fecha).transpose()?;
            let indicador = indicador.parse()?;
            let valor =
                indicadores::obtener_indicador(&self.medida(), indicador, fecha, Utc::now())
                    .await?;
            Ok(valor)
        }
        .await;

        self.registrar("obtener_indicador", resultado)
    }

    pub async fn convertir_monto(
        &self,
        monto: &str,
        de: &str,
        a: &str,
        fecha: Option<&str>,
    ) -> Result<Conversion, Fallo> {
        let resultado = async {
            let fecha = fecha.map(leer_fecha).transpose()?;
            let monto = leer_monto(monto)?;
            let de: Unidad = de.parse()?;
            let a: Unidad = a.parse()?;
            let conversion =
                indicadores::convertir_monto(&self.medida(), monto, de, a, fecha, Utc::now())
                    .await?;
            Ok(conversion)
        }
        .await;

        self.registrar("convertir_monto", resultado)
    }

    pub fn es_feriado(&self, fecha: &str) -> Result<ConsultaFeriado, Fallo> {
        let resultado =
            leer_fecha(fecha).and_then(|fecha| Ok(feriados::es_feriado(fecha, Utc::now())?));
        self.registrar("es_feriado", resultado)
    }

    pub fn listar_feriados(&self, anio: i32) -> Result<ListaFeriados, Fallo> {
        self.registrar(
            "listar_feriados",
            feriados::listar_feriados(anio, Utc::now()).map_err(Fallo::from),
        )
    }

    pub fn es_dia_habil(&self, fecha: &str, calendario: Option<&str>) -> Result<DiaHabil, Fallo> {
        let resultado = leer_fecha(fecha).and_then(|fecha| {
            let calendario = leer_calendario(calendario)?;
            Ok(feriados::es_dia_habil(fecha, calendario, Utc::now())?)
        });
        self.registrar("es_dia_habil", resultado)
    }

    pub fn sumar_dias_habiles(
        &self,
        fecha: &str,
        dias: i64,
        calendario: Option<&str>,
    ) -> Result<SumaDiasHabiles, Fallo> {
        let resultado = leer_fecha(fecha).and_then(|fecha| {
            let calendario = leer_calendario(calendario)?;
            Ok(feriados::sumar_dias_habiles(
                fecha,
                dias,
                calendario,
                Utc::now(),
            )?)
        });
        self.registrar("sumar_dias_habiles", resultado)
    }

    pub fn buscar_comuna(&self, texto: &str) -> Result<BusquedaComunas, Fallo> {
        self.registrar(
            "buscar_comuna",
            territorio::buscar_comuna(texto, Utc::now()).map_err(Fallo::from),
        )
    }

    pub fn listar_comunas(&self, region: &str) -> Result<ListaComunas, Fallo> {
        self.registrar(
            "listar_comunas",
            territorio::listar_comunas(region, Utc::now()).map_err(Fallo::from),
        )
    }
}
