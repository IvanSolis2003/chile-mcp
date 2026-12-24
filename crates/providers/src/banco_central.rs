use std::str::FromStr;
use std::time::Duration;

use chile_core::indicadores::{Indicador, Observacion};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::{ErrorProveedor, Provider};

const URL_BDE: &str = "https://si3.bcentral.cl/SieteRestWS/SieteRestWS.ashx";

pub struct ConfiguracionBde {
    pub url: String,
    pub token: Option<String>,
    pub tiempo_limite: Duration,
    pub reintentos: u32,
    pub espera: Duration,
}

impl Default for ConfiguracionBde {
    fn default() -> Self {
        Self {
            url: URL_BDE.to_string(),
            token: None,
            tiempo_limite: Duration::from_secs(5),
            reintentos: 2,
            espera: Duration::from_millis(300),
        }
    }
}

pub struct BancoCentral {
    cliente: reqwest::Client,
    configuracion: ConfiguracionBde,
}

#[derive(Deserialize)]
struct Respuesta {
    #[serde(rename = "Codigo")]
    codigo: i64,
    #[serde(rename = "Descripcion")]
    descripcion: Option<String>,
    #[serde(rename = "Series")]
    series: Option<Serie>,
}

#[derive(Deserialize)]
struct Serie {
    #[serde(rename = "Obs")]
    observaciones: Option<Vec<ObservacionBde>>,
}

#[derive(Deserialize)]
struct ObservacionBde {
    #[serde(rename = "indexDateString")]
    fecha: String,
    value: String,
    #[serde(rename = "statusCode")]
    estado: String,
}

fn codigo_de_serie(indicador: Indicador) -> &'static str {
    match indicador {
        Indicador::Uf => "F073.UFF.PRE.Z.D",
        Indicador::Utm => "F073.UTR.PRE.Z.M",
        Indicador::Dolar => "F073.TCO.PRE.Z.D",
        Indicador::Euro => "F072.CLP.EUR.N.O.D",
        Indicador::Ipc => "F074.IPC.VAR.Z.EP23.C.M",
        Indicador::IpcIndice => "F074.IPC.IND.Z.EP23.C.M",
    }
}

fn clasificar(error: reqwest::Error) -> ErrorProveedor {
    if error.is_timeout() {
        ErrorProveedor::TiempoAgotado
    } else {
        ErrorProveedor::Conexion
    }
}

fn interpretar(cuerpo: &str) -> Result<Vec<Observacion>, ErrorProveedor> {
    let respuesta: Respuesta = serde_json::from_str(cuerpo.trim_start_matches('\u{feff}'))
        .map_err(|_| ErrorProveedor::Formato)?;

    if respuesta.codigo != 0 {
        return Err(ErrorProveedor::Rechazo {
            codigo: respuesta.codigo,
            descripcion: respuesta.descripcion.unwrap_or_default(),
        });
    }

    respuesta
        .series
        .and_then(|serie| serie.observaciones)
        .unwrap_or_default()
        .into_iter()
        .filter(|observacion| observacion.estado == "OK")
        .map(|observacion| {
            Ok(Observacion {
                fecha: NaiveDate::parse_from_str(&observacion.fecha, "%d-%m-%Y")
                    .map_err(|_| ErrorProveedor::Formato)?,
                valor: Decimal::from_str(&observacion.value)
                    .map_err(|_| ErrorProveedor::Formato)?,
            })
        })
        .collect()
}

impl BancoCentral {
    pub fn nuevo(configuracion: ConfiguracionBde) -> Result<Self, ErrorProveedor> {
        let cliente = reqwest::Client::builder()
            .timeout(configuracion.tiempo_limite)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(clasificar)?;

        Ok(Self {
            cliente,
            configuracion,
        })
    }

    async fn consultar(
        &self,
        parametros: &[(&str, &str)],
    ) -> Result<Vec<Observacion>, ErrorProveedor> {
        let respuesta = self
            .cliente
            .get(&self.configuracion.url)
            .query(parametros)
            .send()
            .await
            .map_err(clasificar)?;

        let estado = respuesta.status();
        if !estado.is_success() {
            return Err(ErrorProveedor::Estado(estado.as_u16()));
        }

        interpretar(&respuesta.text().await.map_err(clasificar)?)
    }
}

impl Provider for BancoCentral {
    fn nombre(&self) -> &'static str {
        "Banco Central de Chile (API BDE)"
    }

    async fn observaciones(
        &self,
        indicador: Indicador,
        desde: NaiveDate,
        hasta: NaiveDate,
    ) -> Result<Vec<Observacion>, ErrorProveedor> {
        let token = self
            .configuracion
            .token
            .as_deref()
            .ok_or(ErrorProveedor::SinCredenciales)?;
        let desde = desde.to_string();
        let hasta = hasta.to_string();
        let parametros = [
            ("token", token),
            ("function", "GetSeries"),
            ("timeseries", codigo_de_serie(indicador)),
            ("firstdate", desde.as_str()),
            ("lastdate", hasta.as_str()),
        ];

        let mut intento = 0;
        loop {
            match self.consultar(&parametros).await {
                Err(error) if error.es_transitorio() && intento < self.configuracion.reintentos => {
                    intento += 1;
                    tokio::time::sleep(self.configuracion.espera * intento).await;
                }
                resultado => return resultado,
            }
        }
    }
}
