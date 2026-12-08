use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use chile_core::indicadores::{ErrorIndicador, FuenteIndicadores, Indicador, Lectura};
use chrono::{NaiveDate, Utc};

use crate::Provider;
use crate::respaldo::{Guardado, Respaldo};

const UNA_HORA: Duration = Duration::from_secs(60 * 60);
const UN_DIA: Duration = Duration::from_secs(24 * 60 * 60);

type Memoria = HashMap<(Indicador, NaiveDate), (Lectura, Instant)>;

pub struct ConCache<P> {
    proveedor: P,
    respaldo: Respaldo,
    memoria: Mutex<Memoria>,
    duracion_fija: Option<Duration>,
}

fn duracion_por_defecto(indicador: Indicador) -> Duration {
    if indicador.es_mensual() {
        UN_DIA
    } else {
        UNA_HORA
    }
}

impl<P: Provider> ConCache<P> {
    pub fn nuevo(proveedor: P, respaldo: Respaldo) -> Self {
        Self {
            proveedor,
            respaldo,
            memoria: Mutex::default(),
            duracion_fija: None,
        }
    }

    pub fn con_duracion(mut self, duracion: Duration) -> Self {
        self.duracion_fija = Some(duracion);
        self
    }

    fn memoria(&self) -> MutexGuard<'_, Memoria> {
        self.memoria.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn en_memoria(&self, clave: (Indicador, NaiveDate)) -> Option<Lectura> {
        self.memoria()
            .get(&clave)
            .filter(|(_, vence)| Instant::now() < *vence)
            .map(|(lectura, _)| Lectura {
                dato_en_cache: true,
                ..lectura.clone()
            })
    }

    fn recordar(&self, clave: (Indicador, NaiveDate), lectura: Lectura) {
        let ahora = Instant::now();
        let duracion = self
            .duracion_fija
            .unwrap_or_else(|| duracion_por_defecto(clave.0));
        let mut memoria = self.memoria();
        memoria.retain(|_, (_, vence)| ahora < *vence);
        memoria.insert(clave, (lectura, ahora + duracion));
    }

    fn desde_respaldo(
        &self,
        indicador: Indicador,
        fecha: Option<NaiveDate>,
        hoy: NaiveDate,
        motivo: String,
    ) -> Result<Lectura, ErrorIndicador> {
        let guardado = match fecha {
            Some(pedida) => self.respaldo.por_fecha(indicador, pedida),
            None => self.respaldo.ultimo(indicador, hoy),
        };

        match guardado {
            Ok(Some(guardado)) => Ok(Lectura {
                aviso: Some(format!(
                    "La fuente no respondió ({motivo}). Se entrega el último valor guardado, vigente al {}.",
                    guardado.observacion.fecha
                )),
                observacion: guardado.observacion,
                fuente: guardado.fuente,
                dato_en: guardado.dato_en,
                dato_en_cache: true,
            }),
            _ => Err(ErrorIndicador::FuenteNoDisponible(motivo)),
        }
    }
}

impl<P: Provider> FuenteIndicadores for ConCache<P> {
    async fn leer(
        &self,
        indicador: Indicador,
        fecha: Option<NaiveDate>,
        hoy: NaiveDate,
    ) -> Result<Lectura, ErrorIndicador> {
        let pedida = fecha.unwrap_or(hoy);
        let clave = (indicador, pedida);
        if let Some(lectura) = self.en_memoria(clave) {
            return Ok(lectura);
        }

        let observaciones = match self
            .proveedor
            .observaciones(indicador, indicador.desde(pedida), pedida)
            .await
        {
            Ok(observaciones) => observaciones,
            Err(error) => {
                return self.desde_respaldo(indicador, fecha, hoy, error.to_string());
            }
        };

        let vigente = observaciones
            .into_iter()
            .filter(|observacion| indicador.vale_para(pedida, observacion.fecha))
            .max_by_key(|observacion| observacion.fecha);

        let Some(observacion) = vigente else {
            return match fecha {
                Some(pedida) => Err(ErrorIndicador::FechaFueraDeRango {
                    indicador: indicador.codigo(),
                    fecha: pedida,
                }),
                None => self.desde_respaldo(
                    indicador,
                    None,
                    hoy,
                    "no entregó un valor vigente".to_string(),
                ),
            };
        };

        let guardado = Guardado {
            observacion,
            fuente: self.proveedor.nombre().to_string(),
            dato_en: Utc::now(),
        };
        let aviso = self
            .respaldo
            .guardar(indicador, pedida, &guardado)
            .err()
            .map(|error| error.to_string());
        let lectura = Lectura {
            observacion,
            fuente: guardado.fuente,
            dato_en: guardado.dato_en,
            dato_en_cache: false,
            aviso,
        };
        self.recordar(clave, lectura.clone());

        Ok(lectura)
    }
}
