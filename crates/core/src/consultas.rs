use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::ErrorCalculo;
use crate::entradas;
use crate::feriado_proporcional::{self, CalculoFeriadoProporcional, DatosFeriado};
use crate::feriados::{
    self, Calendario, ConsultaFeriado, DiaHabil, ErrorFeriado, ListaFeriados, SumaDiasHabiles,
};
use crate::finiquito::{self, CalculoFiniquito, EntradaFiniquito, UfUsada};
use crate::gratificacion::{self, CalculoGratificacion, Periodo};
use crate::honorarios::{self, CalculoHonorarios};
use crate::hora_extra::{self, CalculoHoraExtra};
use crate::indicadores::{
    self, Conversion, ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Unidad, ValorIndicador,
};
use crate::metricas::Metricas;
use crate::monto_en_palabras::{self, Moneda, MontoEnPalabras};
use crate::permiso_circulacion::{self, CalculoPermisoCirculacion, UtmUsada};
use crate::reajuste::{self, CalculoReajuste};
use crate::recordatorio::{self, Recordatorio};
use crate::revision_tecnica::{self, ConsultaMesRevision};
use crate::rut::{self, ErrorRut, ValidacionRut};
use crate::territorio::{self, BusquedaComunas, ErrorTerritorio, ListaComunas};

const FUENTE_EXTERNA: &str = "banco_central";

pub const LIMITES_RUT: &str = "Solo verifica el dígito verificador (módulo 11). No confirma que el RUT exista ni a quién pertenece.";
const LIMITES_INDICADOR: &str = "Serie publicada por el Banco Central de Chile. La UF, el dólar y el euro son valores diarios; la UTM y el IPC son mensuales. Si la fuente no responde, se entrega el último valor guardado con un aviso.";
const LIMITES_CONVERSION: &str = "Usa los valores del Banco Central de la fecha pedida, no una cotización de compra o venta. El resultado se redondea a 6 decimales.";
pub const LIMITES_FERIADOS: &str = "Datos propios contrastados entre fuentes no oficiales; no es una fuente oficial. Solo feriados nacionales: no incluye los regionales ni los comunales.";
pub const LIMITES_HONORARIOS: &str = "La retención es un anticipo del impuesto, no el impuesto final. No calcula cotizaciones previsionales ni la devolución de la Operación Renta. La tasa es la del año de la fecha de emisión; el redondeo es al peso más cercano.";
pub const LIMITES_HORA_EXTRA: &str = "Solo sueldo mensual con la jornada ordinaria máxima vigente en la fecha; la Dirección del Trabajo solo publica el cálculo para esa jornada. No cubre sueldo diario, por hora ni variable, ni jornada parcial. Usa el sueldo pactado: no lo reemplaza por el ingreso mínimo. No valida el máximo de horas extra por día ni las distribuye entre meses. Los minutos se ingresan como fracción de hora.";
pub const LIMITES_REAJUSTE: &str = "Usa el índice general del IPC (base anual 2023 = 100, empalmado) del INE publicado por el Banco Central; la variación se redondea a un decimal, como la publica el INE. El contrato define qué meses comparar y cada cuánto se reajusta. No cubre reajustes en UF ni cláusulas con tope o piso. El IPC de un mes se publica a comienzos del mes siguiente; si falta, se informa el último mes disponible.";
pub const LIMITES_GRATIFICACION: &str = "Solo la modalidad del artículo 50 del Código del Trabajo (25 % de lo devengado con tope de 4,75 ingresos mínimos); no cubre la del artículo 47. El cálculo anual usa el ingreso mínimo vigente al 31 de diciembre. La modalidad mensual es una referencia NO OFICIAL: la Dirección del Trabajo no publica una cuota mensual, el tope es el anual dividido en 12 y el monto es un anticipo que puede requerir ajuste al cierre del año. Qué conceptos cuentan como remuneración no está verificado en fuente oficial.";
pub const LIMITES_RECORDATORIO: &str = "Genera el archivo .ics y no guarda ni envía nada: crear el evento queda en tu calendario o flujo. El ajuste usa el calendario de lunes a viernes y solo feriados nacionales, sin feriados regionales ni comunales. El evento es de día completo y la alarma suena a las 09:00 hora local del día del aviso, contado en días corridos. El identificador del evento sale del título y de la fecha original: importar el mismo evento dos veces lo actualiza en vez de duplicarlo.";
pub const LIMITES_FERIADO_PROPORCIONAL: &str = "EXPERIMENTAL: pendiente de revisión por un contador o abogado laboral. Sigue el método de la Dirección del Trabajo (días de feriado ÷ 12 por mes y ÷ 30 por día, contados desde el día siguiente al término, con sábados, domingos y festivos). El sábado es siempre inhábil para el feriado y una fracción de día pasa al siguiente día hábil. No considera feriados regionales ni comunales. Recibe la remuneración diaria ya calculada. Es una estimación y no reemplaza asesoría.";
pub const LIMITES_FINIQUITO: &str = "EXPERIMENTAL: pendiente de revisión por un contador o abogado laboral. Solo el término por necesidades de la empresa (artículo 161) con contrato indefinido iniciado desde el 14-08-1981; no cubre otras causales, trabajadoras de casa particular, obra o faena ni indemnizaciones o topes pactados. La base indemnizatoria se recibe ya calculada y se limita a 90 UF del último día del mes anterior al pago. No descuenta el aporte del empleador al seguro de cesantía, cotizaciones, préstamos ni anticipos. No considera feriados regionales ni comunales. Es una estimación y no reemplaza asesoría.";
pub const LIMITES_PERMISO_CIRCULACION: &str = "Solo vehículos livianos usados, con la escala progresiva del SII sobre la tasación fiscal en UTM de enero del año. No cubre vehículos nuevos (cálculo proporcional sobre la factura), pesados, eléctricos o híbridos con beneficio, vehículos con liberación aduanera ni pagos atrasados, reajustes o multas. La tasación fiscal se consulta en el SII: esta herramienta no la busca. El redondeo al peso más cercano es una convención propia, porque el SII no declara la regla. Es una estimación del valor base del permiso: el monto final lo fija el municipio y puede incluir otros cobros (por ejemplo el seguro obligatorio).";
pub const LIMITES_REVISION_TECNICA: &str = "Solo calendario por último dígito de la patente. No consulta el estado de la revisión de ningún vehículo ni pide la patente completa. Manda la fecha de vencimiento del certificado vigente, no el mes. No distingue tipos de vehículo ni plazos de vehículos nuevos. El calendario coincide con el calendario anual de prt.cl, cuya página indica una actualización de 2012; la ficha de ChileAtiende no pudo leerse.";
pub const LIMITES_MONTO_EN_PALABRAS: &str = "Solo enteros de 1 a 999.999.999.999 en CLP, USD o EUR; no escribe decimales ni centavos, ni UF ni UTM. Usa el español de Chile con los números escritos con apócope (un peso, veintiún mil pesos). Es una conversión de texto: no es un documento legal ni reemplaza la revisión de un cheque o contrato.";
const LIMITES_TERRITORIO: &str = "Códigos y nombres de la planilla CUT 2018 de SUBDERE; las coordenadas son un punto de referencia de Wikidata, no oficial. Puede no reflejar cambios posteriores a 2018.";

static CONTADOR: AtomicU64 = AtomicU64::new(0);

fn nuevo_check_id() -> String {
    let micros = Utc::now().timestamp_micros().unsigned_abs() & 0xFFFF_FFFF_FFFF;
    let numero = CONTADOR.fetch_add(1, Ordering::Relaxed) & 0xFFFF;
    format!("chk_{micros:012x}{numero:04x}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Respuesta<T> {
    #[serde(flatten)]
    pub datos: T,
    pub check_id: String,
    pub limitaciones: &'static str,
}

#[derive(Debug, Clone)]
pub struct DatosFeriadoTexto {
    pub meses: i64,
    pub dias: i64,
    pub dias_feriado_anual: Option<String>,
    pub feriado_pendiente: Option<String>,
    pub remuneracion_diaria: String,
}

#[derive(Debug, Clone)]
pub struct SolicitudFiniquito {
    pub fecha_inicio: String,
    pub fecha_termino: String,
    pub fecha_pago: String,
    pub base_indemnizatoria: String,
    pub aviso_30_dias: bool,
    pub causal: String,
    pub tipo_contrato: String,
    pub trabajadora_casa_particular: bool,
    pub indemnizacion_pactada: bool,
    pub feriado: Option<DatosFeriadoTexto>,
    pub remuneraciones_pendientes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Fallo {
    pub codigo: &'static str,
    pub mensaje: String,
    pub check_id: String,
}

impl Fallo {
    pub fn parametro_invalido(mensaje: impl Into<String>) -> Self {
        Self {
            codigo: "PARAMETRO_INVALIDO",
            mensaje: mensaje.into(),
            check_id: nuevo_check_id(),
        }
    }

    pub fn parametro_no_vigente(mensaje: impl Into<String>) -> Self {
        Self {
            codigo: "PARAMETRO_NO_VIGENTE",
            mensaje: mensaje.into(),
            check_id: nuevo_check_id(),
        }
    }
}

impl From<ErrorRut> for Fallo {
    fn from(error: ErrorRut) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
            check_id: nuevo_check_id(),
        }
    }
}

impl From<ErrorIndicador> for Fallo {
    fn from(error: ErrorIndicador) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
            check_id: nuevo_check_id(),
        }
    }
}

impl From<ErrorFeriado> for Fallo {
    fn from(error: ErrorFeriado) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
            check_id: nuevo_check_id(),
        }
    }
}

impl From<ErrorCalculo> for Fallo {
    fn from(error: ErrorCalculo) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
            check_id: nuevo_check_id(),
        }
    }
}

impl From<ErrorTerritorio> for Fallo {
    fn from(error: ErrorTerritorio) -> Self {
        Self {
            codigo: error.codigo(),
            mensaje: error.to_string(),
            check_id: nuevo_check_id(),
        }
    }
}

fn leer_fecha(texto: &str) -> Result<NaiveDate, Fallo> {
    entradas::leer_fecha(texto).map_err(Fallo::parametro_invalido)
}

fn leer_numero(texto: &str, nombre: &str) -> Result<Decimal, Fallo> {
    entradas::leer_numero(texto, nombre).map_err(Fallo::parametro_invalido)
}

fn leer_monto(texto: &str) -> Result<Decimal, Fallo> {
    entradas::leer_monto(texto).map_err(Fallo::parametro_invalido)
}

fn leer_mes(texto: &str) -> Result<NaiveDate, Fallo> {
    entradas::leer_mes(texto).map_err(Fallo::parametro_invalido)
}

fn leer_datos_de_feriado(datos: &DatosFeriadoTexto) -> Result<DatosFeriado, Fallo> {
    Ok(DatosFeriado {
        meses: datos.meses,
        dias: datos.dias,
        dias_feriado_anual: datos
            .dias_feriado_anual
            .as_deref()
            .map(|texto| leer_numero(texto, "los días de feriado anual"))
            .transpose()?,
        feriado_pendiente: datos
            .feriado_pendiente
            .as_deref()
            .map(|texto| leer_numero(texto, "el feriado pendiente"))
            .transpose()?
            .unwrap_or_default(),
        remuneracion_diaria: leer_numero(&datos.remuneracion_diaria, "la remuneración diaria")?,
    })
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
        limitaciones: &'static str,
        resultado: Result<T, Fallo>,
    ) -> Result<Respuesta<T>, Fallo> {
        let estado = resultado
            .as_ref()
            .map_or_else(|fallo| fallo.codigo, |_| "ok");
        self.metricas.registrar_consulta(herramienta, estado);
        let respuesta = resultado.map(|datos| Respuesta {
            datos,
            check_id: nuevo_check_id(),
            limitaciones,
        });
        let check_id = match &respuesta {
            Ok(respuesta) => &respuesta.check_id,
            Err(fallo) => &fallo.check_id,
        };
        tracing::info!(herramienta, resultado = estado, check_id = %check_id, "consulta");
        respuesta
    }

    pub fn validar_rut(&self, texto: &str) -> Result<Respuesta<ValidacionRut>, Fallo> {
        let respuesta = self.registrar(
            "validar_rut",
            LIMITES_RUT,
            rut::validar_rut(texto, Utc::now()).map_err(Fallo::from),
        );
        if let (Ok(respuesta), Ok(rut)) = (&respuesta, rut::validar(texto)) {
            tracing::info!(check_id = %respuesta.check_id, rut = %rut.enmascarado(), "validación de RUT");
        }
        respuesta
    }

    pub async fn obtener_indicador(
        &self,
        indicador: &str,
        fecha: Option<&str>,
    ) -> Result<Respuesta<ValorIndicador>, Fallo> {
        let resultado = async {
            let fecha = fecha.map(leer_fecha).transpose()?;
            let indicador = indicador.parse()?;
            let valor =
                indicadores::obtener_indicador(&self.medida(), indicador, fecha, Utc::now())
                    .await?;
            Ok(valor)
        }
        .await;

        self.registrar("obtener_indicador", LIMITES_INDICADOR, resultado)
    }

    pub async fn convertir_monto(
        &self,
        monto: &str,
        de: &str,
        a: &str,
        fecha: Option<&str>,
    ) -> Result<Respuesta<Conversion>, Fallo> {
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

        self.registrar("convertir_monto", LIMITES_CONVERSION, resultado)
    }

    pub async fn calcular_permiso_circulacion(
        &self,
        tasacion_fiscal: &str,
        anio: i32,
    ) -> Result<Respuesta<CalculoPermisoCirculacion>, Fallo> {
        let resultado = async {
            let tasacion = leer_monto(tasacion_fiscal)?;
            permiso_circulacion::validar(tasacion, anio)?;
            let enero = permiso_circulacion::enero_de(anio)?;
            let utm = indicadores::obtener_indicador(
                &self.medida(),
                Indicador::Utm,
                Some(enero),
                Utc::now(),
            )
            .await
            .map_err(|error| match error {
                ErrorIndicador::FechaFueraDeRango { .. } => Fallo::parametro_no_vigente(format!(
                    "la UTM de enero de {anio} aún no está publicada"
                )),
                otro => Fallo::from(otro),
            })?;
            let utm = UtmUsada {
                valor: utm.valor,
                fecha: utm.fecha_vigencia,
                fuente: utm.fuente,
            };
            Ok(permiso_circulacion::calcular_permiso_circulacion(
                tasacion,
                anio,
                &utm,
                Utc::now(),
            )?)
        }
        .await;

        self.registrar(
            "calcular_permiso_circulacion",
            LIMITES_PERMISO_CIRCULACION,
            resultado,
        )
    }

    pub fn consultar_mes_revision(
        &self,
        ultimo_digito: &str,
        fecha: Option<&str>,
    ) -> Result<Respuesta<ConsultaMesRevision>, Fallo> {
        let resultado = (|| {
            let ultimo_digito = revision_tecnica::leer_digito(ultimo_digito)?;
            let ahora = Utc::now();
            let fecha = match fecha {
                Some(texto) => leer_fecha(texto)?,
                None => indicadores::hoy_en_chile(ahora),
            };
            Ok(revision_tecnica::consultar_mes_revision(
                ultimo_digito,
                fecha,
                ahora,
            )?)
        })();
        self.registrar(
            "consultar_mes_revision",
            LIMITES_REVISION_TECNICA,
            resultado,
        )
    }

    pub fn monto_en_palabras(
        &self,
        monto: &str,
        moneda: Option<&str>,
    ) -> Result<Respuesta<MontoEnPalabras>, Fallo> {
        let resultado = (|| {
            let monto = leer_monto(monto)?;
            let moneda = moneda
                .map(str::parse::<Moneda>)
                .transpose()?
                .unwrap_or(Moneda::Clp);
            Ok(monto_en_palabras::monto_en_palabras(
                monto,
                moneda,
                Utc::now(),
            )?)
        })();
        self.registrar("monto_en_palabras", LIMITES_MONTO_EN_PALABRAS, resultado)
    }

    pub fn calcular_gratificacion(
        &self,
        remuneracion_mensual: Option<&str>,
        fecha: Option<&str>,
        remuneraciones_anuales: Option<&str>,
        anio: Option<i32>,
    ) -> Result<Respuesta<CalculoGratificacion>, Fallo> {
        let resultado = (|| {
            let periodo =
                Periodo::desde_texto(remuneracion_mensual, fecha, remuneraciones_anuales, anio)
                    .map_err(Fallo::parametro_invalido)?;
            Ok(gratificacion::calcular_gratificacion(periodo, Utc::now())?)
        })();
        self.registrar("calcular_gratificacion", LIMITES_GRATIFICACION, resultado)
    }

    pub fn crear_recordatorio(
        &self,
        titulo: &str,
        fecha: &str,
        dias_aviso: i64,
        ajuste: &str,
        descripcion: Option<&str>,
    ) -> Result<Respuesta<Recordatorio>, Fallo> {
        let resultado = (|| {
            let fecha = leer_fecha(fecha)?;
            let ajuste = ajuste.parse()?;
            Ok(recordatorio::crear_recordatorio(
                titulo,
                fecha,
                dias_aviso,
                ajuste,
                descripcion,
                Utc::now(),
            )?)
        })();
        self.registrar("crear_recordatorio", LIMITES_RECORDATORIO, resultado)
    }

    pub fn calcular_feriado_proporcional(
        &self,
        fecha_termino: &str,
        datos: &DatosFeriadoTexto,
    ) -> Result<Respuesta<CalculoFeriadoProporcional>, Fallo> {
        let resultado = (|| {
            let fecha_termino = leer_fecha(fecha_termino)?;
            let datos = leer_datos_de_feriado(datos)?;
            Ok(feriado_proporcional::calcular_feriado_proporcional(
                &datos,
                fecha_termino,
                Utc::now(),
            )?)
        })();
        self.registrar(
            "calcular_feriado_proporcional",
            LIMITES_FERIADO_PROPORCIONAL,
            resultado,
        )
    }

    pub async fn calcular_finiquito(
        &self,
        solicitud: &SolicitudFiniquito,
    ) -> Result<Respuesta<CalculoFiniquito>, Fallo> {
        let resultado = async {
            let entrada = EntradaFiniquito {
                fecha_inicio: leer_fecha(&solicitud.fecha_inicio)?,
                fecha_termino: leer_fecha(&solicitud.fecha_termino)?,
                fecha_pago: leer_fecha(&solicitud.fecha_pago)?,
                base_indemnizatoria: leer_numero(
                    &solicitud.base_indemnizatoria,
                    "la base indemnizatoria",
                )?,
                aviso_30_dias: solicitud.aviso_30_dias,
                causal: solicitud.causal.clone(),
                tipo_contrato: solicitud.tipo_contrato.clone(),
                trabajadora_casa_particular: solicitud.trabajadora_casa_particular,
                indemnizacion_pactada: solicitud.indemnizacion_pactada,
                feriado: solicitud
                    .feriado
                    .as_ref()
                    .map(leer_datos_de_feriado)
                    .transpose()?,
                remuneraciones_pendientes: solicitud
                    .remuneraciones_pendientes
                    .as_deref()
                    .map(|texto| leer_numero(texto, "las remuneraciones pendientes"))
                    .transpose()?
                    .unwrap_or_default(),
            };
            finiquito::validar(&entrada)?;
            let fecha_uf = finiquito::fecha_de_uf(entrada.fecha_pago)?;
            let uf = indicadores::obtener_indicador(
                &self.medida(),
                Indicador::Uf,
                Some(fecha_uf),
                Utc::now(),
            )
            .await?;
            let uf = UfUsada {
                valor: uf.valor,
                fecha: uf.fecha_vigencia,
                fuente: uf.fuente,
            };
            Ok(finiquito::calcular_finiquito(&entrada, &uf, Utc::now())?)
        }
        .await;

        self.registrar("calcular_finiquito", LIMITES_FINIQUITO, resultado)
    }

    pub async fn reajustar_por_ipc(
        &self,
        monto: &str,
        mes_inicial: &str,
        mes_final: &str,
    ) -> Result<Respuesta<CalculoReajuste>, Fallo> {
        let resultado = async {
            let monto = leer_monto(monto)?;
            let mes_inicial = leer_mes(mes_inicial)?;
            let mes_final = leer_mes(mes_final)?;
            let calculo = reajuste::reajustar_por_ipc(
                &self.medida(),
                monto,
                mes_inicial,
                mes_final,
                Utc::now(),
            )
            .await?;
            Ok(calculo)
        }
        .await;

        self.registrar("reajustar_por_ipc", LIMITES_REAJUSTE, resultado)
    }

    pub fn es_feriado(&self, fecha: &str) -> Result<Respuesta<ConsultaFeriado>, Fallo> {
        let resultado =
            leer_fecha(fecha).and_then(|fecha| Ok(feriados::es_feriado(fecha, Utc::now())?));
        self.registrar("es_feriado", LIMITES_FERIADOS, resultado)
    }

    pub fn listar_feriados(&self, anio: i32) -> Result<Respuesta<ListaFeriados>, Fallo> {
        self.registrar(
            "listar_feriados",
            LIMITES_FERIADOS,
            feriados::listar_feriados(anio, Utc::now()).map_err(Fallo::from),
        )
    }

    pub fn es_dia_habil(
        &self,
        fecha: &str,
        calendario: Option<&str>,
    ) -> Result<Respuesta<DiaHabil>, Fallo> {
        let resultado = leer_fecha(fecha).and_then(|fecha| {
            let calendario = leer_calendario(calendario)?;
            Ok(feriados::es_dia_habil(fecha, calendario, Utc::now())?)
        });
        self.registrar("es_dia_habil", LIMITES_FERIADOS, resultado)
    }

    pub fn sumar_dias_habiles(
        &self,
        fecha: &str,
        dias: i64,
        calendario: Option<&str>,
    ) -> Result<Respuesta<SumaDiasHabiles>, Fallo> {
        let resultado = leer_fecha(fecha).and_then(|fecha| {
            let calendario = leer_calendario(calendario)?;
            Ok(feriados::sumar_dias_habiles(
                fecha,
                dias,
                calendario,
                Utc::now(),
            )?)
        });
        self.registrar("sumar_dias_habiles", LIMITES_FERIADOS, resultado)
    }

    pub fn calcular_honorarios(
        &self,
        monto: &str,
        tipo_monto: &str,
        fecha_emision: &str,
    ) -> Result<Respuesta<CalculoHonorarios>, Fallo> {
        let resultado = (|| {
            let monto = leer_monto(monto)?;
            let tipo_monto = tipo_monto.parse()?;
            let fecha_emision = leer_fecha(fecha_emision)?;
            Ok(honorarios::calcular_honorarios(
                monto,
                tipo_monto,
                fecha_emision,
                Utc::now(),
            )?)
        })();
        self.registrar("calcular_honorarios", LIMITES_HONORARIOS, resultado)
    }

    pub fn calcular_hora_extra(
        &self,
        sueldo_mensual: &str,
        jornada_semanal: &str,
        horas_extra: &str,
        fecha: &str,
        recargo: Option<&str>,
    ) -> Result<Respuesta<CalculoHoraExtra>, Fallo> {
        let resultado = (|| {
            let sueldo_mensual = leer_monto(sueldo_mensual)?;
            let jornada_semanal = leer_numero(jornada_semanal, "la jornada semanal")?;
            let horas_extra = leer_numero(horas_extra, "las horas extra")?;
            let recargo = recargo
                .map(|texto| leer_numero(texto, "el recargo"))
                .transpose()?;
            let fecha = leer_fecha(fecha)?;
            Ok(hora_extra::calcular_hora_extra(
                sueldo_mensual,
                jornada_semanal,
                horas_extra,
                fecha,
                recargo,
                Utc::now(),
            )?)
        })();
        self.registrar("calcular_hora_extra", LIMITES_HORA_EXTRA, resultado)
    }

    pub fn buscar_comuna(&self, texto: &str) -> Result<Respuesta<BusquedaComunas>, Fallo> {
        self.registrar(
            "buscar_comuna",
            LIMITES_TERRITORIO,
            territorio::buscar_comuna(texto, Utc::now()).map_err(Fallo::from),
        )
    }

    pub fn listar_comunas(&self, region: &str) -> Result<Respuesta<ListaComunas>, Fallo> {
        self.registrar(
            "listar_comunas",
            LIMITES_TERRITORIO,
            territorio::listar_comunas(region, Utc::now()).map_err(Fallo::from),
        )
    }
}

#[cfg(test)]
mod pruebas {
    use std::collections::HashSet;

    use chrono::DateTime;

    use super::*;
    use crate::indicadores::Observacion;

    struct FuenteFija;

    impl FuenteIndicadores for FuenteFija {
        async fn leer(
            &self,
            _indicador: Indicador,
            fecha: Option<NaiveDate>,
            hoy: NaiveDate,
        ) -> Result<Lectura, ErrorIndicador> {
            Ok(Lectura {
                observacion: Observacion {
                    fecha: fecha.unwrap_or(hoy),
                    valor: Decimal::new(900, 0),
                },
                fuente: "fija".to_string(),
                dato_en: DateTime::UNIX_EPOCH,
                dato_en_cache: false,
                aviso: None,
            })
        }
    }

    #[test]
    fn el_check_id_tiene_formato_fijo_y_no_se_repite() {
        let ids: HashSet<String> = (0..1000).map(|_| nuevo_check_id()).collect();

        assert_eq!(ids.len(), 1000);
        assert!(
            ids.iter()
                .all(|id| id.len() == 20 && id.starts_with("chk_"))
        );
    }

    #[test]
    fn una_respuesta_buena_trae_check_id_y_limitaciones() {
        let consultas = Consultas::nuevas(FuenteFija);
        let respuesta = consultas.validar_rut("12.345.678-5").unwrap();

        assert!(respuesta.check_id.starts_with("chk_"));
        assert_eq!(respuesta.limitaciones, LIMITES_RUT);
        let texto = serde_json::to_value(&respuesta).unwrap();
        assert_eq!(texto["rut"], "12.345.678-5");
        assert_eq!(texto["check_id"], respuesta.check_id);
    }

    #[test]
    fn un_fallo_trae_check_id_distinto_en_cada_consulta() {
        let consultas = Consultas::nuevas(FuenteFija);
        let primero = consultas.validar_rut("12.345.678-9").unwrap_err();
        let segundo = consultas.validar_rut("12.345.678-9").unwrap_err();

        assert_eq!(primero.codigo, "RUT_INVALIDO");
        assert!(primero.check_id.starts_with("chk_"));
        assert_ne!(primero.check_id, segundo.check_id);
    }

    #[tokio::test]
    async fn cada_familia_de_herramientas_declara_sus_limitaciones() {
        let consultas = Consultas::nuevas(FuenteFija);

        let indicador = consultas.obtener_indicador("uf", None).await.unwrap();
        assert_eq!(indicador.limitaciones, LIMITES_INDICADOR);
        let conversion = consultas
            .convertir_monto("1", "UF", "CLP", None)
            .await
            .unwrap();
        assert_eq!(conversion.limitaciones, LIMITES_CONVERSION);
        let feriado = consultas.es_feriado("2026-12-25").unwrap();
        assert_eq!(feriado.limitaciones, LIMITES_FERIADOS);
        let comunas = consultas.listar_comunas("Maule").unwrap();
        assert_eq!(comunas.limitaciones, LIMITES_TERRITORIO);
    }
}
