use std::sync::Arc;

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chile_core::consultas::{Consultas, DatosFeriadoTexto, Fallo, Respuesta, SolicitudFiniquito};
use chile_core::feriado_proporcional::CalculoFeriadoProporcional;
use chile_core::feriados::{ConsultaFeriado, DiaHabil, ListaFeriados, SumaDiasHabiles};
use chile_core::finiquito::CalculoFiniquito;
use chile_core::gratificacion::CalculoGratificacion;
use chile_core::honorarios::CalculoHonorarios;
use chile_core::hora_extra::CalculoHoraExtra;
use chile_core::indicadores::{Conversion, FuenteIndicadores, ValorIndicador};
use chile_core::monto_en_palabras::MontoEnPalabras;
use chile_core::permiso_circulacion::CalculoPermisoCirculacion;
use chile_core::reajuste::CalculoReajuste;
use chile_core::recordatorio::Recordatorio;
use chile_core::revision_tecnica::ConsultaMesRevision;
use chile_core::rut::ValidacionRut;
use chile_core::territorio::{BusquedaComunas, ListaComunas};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::{IntoParams, ToSchema};

use crate::documentacion::documento_openapi;

type Estado<F> = State<Arc<Consultas<F>>>;
type Parametros<T> = Result<Query<T>, QueryRejection>;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosRut {
    /// RUT a validar, con o sin puntos y guion.
    rut: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosIndicador {
    /// Fecha en formato AAAA-MM-DD. Si se omite, se usa hoy en Chile.
    fecha: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosConversion {
    /// Monto a convertir, con punto decimal.
    monto: String,
    /// Unidad de origen: CLP, UF, UTM, USD o EUR.
    de: String,
    /// Unidad de destino: CLP, UF, UTM, USD o EUR.
    a: String,
    /// Fecha de la tasa en formato AAAA-MM-DD. Si se omite, se usa hoy en Chile.
    fecha: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosFecha {
    /// Fecha en formato AAAA-MM-DD.
    fecha: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosDiaHabil {
    /// Fecha en formato AAAA-MM-DD.
    fecha: String,
    /// lunes_a_viernes (por defecto) o lunes_a_sabado.
    calendario: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosSuma {
    /// Fecha inicial en formato AAAA-MM-DD.
    fecha: String,
    /// Días hábiles a sumar; un número negativo resta.
    dias: i64,
    /// lunes_a_viernes (por defecto) o lunes_a_sabado.
    calendario: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosTexto {
    /// Nombre de la comuna; tolera tildes, mayúsculas y un error de tipeo.
    texto: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosRegion {
    /// Región por nombre, alias o código.
    region: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(untagged)]
enum Monto {
    #[schema(value_type = f64)]
    Numero(serde_json::Number),
    Texto(String),
}

impl Monto {
    fn como_texto(&self) -> String {
        match self {
            Self::Numero(numero) => numero.to_string(),
            Self::Texto(texto) => texto.clone(),
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoHonorarios {
    /// Monto en pesos enteros, como número o texto.
    monto: Monto,
    /// bruto (lo que se cobra) o liquido (lo que se quiere recibir).
    tipo_monto: String,
    /// Fecha de emisión de la boleta en formato AAAA-MM-DD; define la tasa de retención.
    fecha_emision: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoHoraExtra {
    /// Sueldo mensual pactado en pesos enteros, como número o texto.
    sueldo_mensual: Monto,
    /// Jornada semanal en horas; debe ser la jornada máxima vigente en la fecha.
    jornada_semanal: Monto,
    /// Horas extra trabajadas; los minutos van como fracción de hora.
    horas_extra: Monto,
    /// Fecha en que se hicieron las horas extra, en formato AAAA-MM-DD.
    fecha: String,
    /// Recargo como fracción del valor de la hora; 0.5 (50 %) es el mínimo y el valor por defecto.
    recargo: Option<Monto>,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoReajuste {
    /// Monto a reajustar en pesos enteros, como número o texto.
    monto: Monto,
    /// Mes del monto original en formato AAAA-MM.
    mes_inicial: String,
    /// Mes hasta el que se reajusta en formato AAAA-MM.
    mes_final: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoGratificacion {
    /// Modalidad mensual (referencia no oficial): remuneración mensual en pesos enteros. Va junto con fecha.
    remuneracion_mensual: Option<Monto>,
    /// Modalidad mensual: fecha en formato AAAA-MM-DD.
    fecha: Option<String>,
    /// Modalidad anual: total de remuneraciones devengadas en el año. Va junto con anio.
    remuneraciones_anuales: Option<Monto>,
    /// Modalidad anual: año de la gratificación.
    anio: Option<i32>,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoPermisoCirculacion {
    /// Tasación fiscal del vehículo en pesos enteros, como número o texto.
    tasacion_fiscal: Monto,
    /// Año del permiso; define la UTM de enero que se usa.
    anio: i32,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoMontoEnPalabras {
    /// Monto entero de 1 a 999999999999, como número o texto.
    monto: Monto,
    /// CLP (por defecto), USD o EUR.
    moneda: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosMesRevision {
    /// Último dígito de la patente, de 0 a 9. No envíes la patente completa.
    ultimo_digito: String,
    /// Fecha de referencia en formato AAAA-MM-DD. Si se omite, se usa hoy en Chile.
    fecha: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoRecordatorio {
    /// Título del evento, hasta 200 caracteres.
    titulo: String,
    /// Fecha del vencimiento en formato AAAA-MM-DD.
    fecha: String,
    /// Días corridos antes de la fecha en que suena la alarma, de 0 a 30.
    dias_aviso: i64,
    /// ninguno, habil_anterior o habil_siguiente.
    ajuste: String,
    /// Texto opcional del evento, hasta 2000 caracteres.
    descripcion: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoDatosFeriado {
    /// Meses completos trabajados desde el último período de feriado, de 0 a 11.
    meses: i64,
    /// Días sueltos además de los meses, de 0 a 29.
    dias: i64,
    /// Días hábiles de feriado anual, incluido el progresivo; 15 por defecto.
    dias_feriado_anual: Option<Monto>,
    /// Días hábiles de feriado ya devengados y no tomados; 0 por defecto.
    feriado_pendiente: Option<Monto>,
    /// Remuneración íntegra de un día, ya calculada, en pesos.
    remuneracion_diaria: Monto,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoFeriadoProporcional {
    /// Último día del contrato en formato AAAA-MM-DD; el cómputo parte al día siguiente.
    fecha_termino: String,
    #[serde(flatten)]
    datos: CuerpoDatosFeriado,
}

#[derive(Deserialize, ToSchema)]
pub struct CuerpoFiniquito {
    /// Fecha de inicio del contrato, AAAA-MM-DD; no puede ser anterior al 14-08-1981.
    fecha_inicio: String,
    /// Fecha de término del contrato, AAAA-MM-DD.
    fecha_termino: String,
    /// Fecha de pago del finiquito, AAAA-MM-DD; define la UF del tope de 90 UF.
    fecha_pago: String,
    /// Última remuneración mensual devengada, ya calculada, en pesos enteros.
    base_indemnizatoria: Monto,
    /// true si se avisó el término con a lo menos 30 días de anticipación.
    aviso_30_dias: bool,
    /// Causal de término; solo se acepta necesidades_de_la_empresa.
    causal: String,
    /// Tipo de contrato; solo se acepta indefinido.
    tipo_contrato: String,
    /// true si es trabajadora de casa particular (no está soportado).
    trabajadora_casa_particular: bool,
    /// true si la indemnización o su tope están pactados en el contrato (no está soportado).
    indemnizacion_pactada: bool,
    /// Datos del feriado a pagar; si se omite, no se calcula feriado.
    feriado: Option<CuerpoDatosFeriado>,
    /// Remuneraciones pendientes de pago en pesos enteros; 0 por defecto.
    remuneraciones_pendientes: Option<Monto>,
}

fn datos_de_feriado(cuerpo: CuerpoDatosFeriado) -> DatosFeriadoTexto {
    DatosFeriadoTexto {
        meses: cuerpo.meses,
        dias: cuerpo.dias,
        dias_feriado_anual: cuerpo.dias_feriado_anual.map(|monto| monto.como_texto()),
        feriado_pendiente: cuerpo.feriado_pendiente.map(|monto| monto.como_texto()),
        remuneracion_diaria: cuerpo.remuneracion_diaria.como_texto(),
    }
}

fn rechazo(fallo: Fallo) -> Response {
    let estado = match fallo.codigo {
        "RUT_INVALIDO" | "PARAMETRO_INVALIDO" => StatusCode::BAD_REQUEST,
        "FECHA_FUERA_DE_RANGO" | "PARAMETRO_NO_VIGENTE" | "IPC_NO_PUBLICADO" => {
            StatusCode::NOT_FOUND
        }
        "FUENTE_NO_DISPONIBLE" => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };

    (estado, Json(fallo)).into_response()
}

fn responder<T: Serialize>(resultado: Result<T, Fallo>) -> Response {
    match resultado {
        Ok(valor) => Json(valor).into_response(),
        Err(fallo) => rechazo(fallo),
    }
}

fn leer<T>(parametros: Parametros<T>) -> Result<T, Response> {
    parametros
        .map(|Query(valores)| valores)
        .map_err(|error| rechazo(Fallo::parametro_invalido(error.body_text())))
}

#[utoipa::path(
    get,
    path = "/v1/rut/validar",
    params(ParametrosRut),
    responses(
        (status = 200, body = Respuesta<ValidacionRut>),
        (status = 400, body = Fallo, description = "RUT_INVALIDO o PARAMETRO_INVALIDO")
    )
)]
pub async fn validar_rut<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosRut>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.validar_rut(&p.rut)),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/indicadores/{codigo}",
    params(
        ("codigo" = String, Path, description = "uf, utm, dolar, euro o ipc"),
        ParametrosIndicador
    ),
    responses(
        (status = 200, body = Respuesta<ValorIndicador>),
        (status = 400, body = Fallo),
        (status = 404, body = Fallo, description = "FECHA_FUERA_DE_RANGO"),
        (status = 503, body = Fallo, description = "FUENTE_NO_DISPONIBLE")
    )
)]
pub async fn obtener_indicador<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    Path(codigo): Path<String>,
    parametros: Parametros<ParametrosIndicador>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(
            consultas
                .obtener_indicador(&codigo, p.fecha.as_deref())
                .await,
        ),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/conversiones",
    params(ParametrosConversion),
    responses(
        (status = 200, body = Respuesta<Conversion>),
        (status = 400, body = Fallo),
        (status = 404, body = Fallo),
        (status = 503, body = Fallo)
    )
)]
pub async fn convertir_monto<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosConversion>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(
            consultas
                .convertir_monto(&p.monto, &p.de, &p.a, p.fecha.as_deref())
                .await,
        ),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/feriados/consultar",
    params(ParametrosFecha),
    responses(
        (status = 200, body = Respuesta<ConsultaFeriado>),
        (status = 400, body = Fallo),
        (status = 404, body = Fallo)
    )
)]
pub async fn es_feriado<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosFecha>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.es_feriado(&p.fecha)),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/feriados/{anio}",
    params(("anio" = i32, Path, description = "Año con datos disponibles")),
    responses(
        (status = 200, body = Respuesta<ListaFeriados>),
        (status = 400, body = Fallo),
        (status = 404, body = Fallo)
    )
)]
pub async fn listar_feriados<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    Path(anio): Path<String>,
) -> Response {
    match anio.parse() {
        Ok(anio) => responder(consultas.listar_feriados(anio)),
        Err(_) => rechazo(Fallo::parametro_invalido(format!(
            "el año '{anio}' no es un número"
        ))),
    }
}

#[utoipa::path(
    get,
    path = "/v1/dias-habiles/consultar",
    params(ParametrosDiaHabil),
    responses(
        (status = 200, body = Respuesta<DiaHabil>),
        (status = 400, body = Fallo),
        (status = 404, body = Fallo)
    )
)]
pub async fn es_dia_habil<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosDiaHabil>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.es_dia_habil(&p.fecha, p.calendario.as_deref())),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/dias-habiles/sumar",
    params(ParametrosSuma),
    responses(
        (status = 200, body = Respuesta<SumaDiasHabiles>),
        (status = 400, body = Fallo),
        (status = 404, body = Fallo)
    )
)]
pub async fn sumar_dias_habiles<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosSuma>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.sumar_dias_habiles(&p.fecha, p.dias, p.calendario.as_deref())),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    post,
    path = "/v1/honorarios/calcular",
    request_body = CuerpoHonorarios,
    responses(
        (status = 200, body = Respuesta<CalculoHonorarios>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "PARAMETRO_NO_VIGENTE: no hay tasa para la fecha")
    )
)]
pub async fn calcular_honorarios<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoHonorarios>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(consultas.calcular_honorarios(
            &c.monto.como_texto(),
            &c.tipo_monto,
            &c.fecha_emision,
        )),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con monto, tipo_monto y fecha_emision",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/horas-extra/calcular",
    request_body = CuerpoHoraExtra,
    responses(
        (status = 200, body = Respuesta<CalculoHoraExtra>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "PARAMETRO_NO_VIGENTE: no hay jornada vigente para la fecha")
    )
)]
pub async fn calcular_hora_extra<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoHoraExtra>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(consultas.calcular_hora_extra(
            &c.sueldo_mensual.como_texto(),
            &c.jornada_semanal.como_texto(),
            &c.horas_extra.como_texto(),
            &c.fecha,
            c.recargo.map(|recargo| recargo.como_texto()).as_deref(),
        )),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con sueldo_mensual, jornada_semanal, horas_extra y fecha",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/ipc/reajustar",
    request_body = CuerpoReajuste,
    responses(
        (status = 200, body = Respuesta<CalculoReajuste>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "IPC_NO_PUBLICADO o FECHA_FUERA_DE_RANGO"),
        (status = 503, body = Fallo, description = "FUENTE_NO_DISPONIBLE")
    )
)]
pub async fn reajustar_por_ipc<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoReajuste>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(
            consultas
                .reajustar_por_ipc(&c.monto.como_texto(), &c.mes_inicial, &c.mes_final)
                .await,
        ),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con monto, mes_inicial y mes_final",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/gratificacion/calcular",
    request_body = CuerpoGratificacion,
    responses(
        (status = 200, body = Respuesta<CalculoGratificacion>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "PARAMETRO_NO_VIGENTE: no hay ingreso mínimo para la fecha")
    )
)]
pub async fn calcular_gratificacion<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoGratificacion>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(
            consultas.calcular_gratificacion(
                c.remuneracion_mensual
                    .map(|monto| monto.como_texto())
                    .as_deref(),
                c.fecha.as_deref(),
                c.remuneraciones_anuales
                    .map(|monto| monto.como_texto())
                    .as_deref(),
                c.anio,
            ),
        ),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con remuneracion_mensual y fecha, o remuneraciones_anuales y anio",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/feriado-proporcional/calcular",
    request_body = CuerpoFeriadoProporcional,
    responses(
        (status = 200, body = Respuesta<CalculoFeriadoProporcional>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "FECHA_FUERA_DE_RANGO o PARAMETRO_NO_VIGENTE")
    )
)]
pub async fn calcular_feriado_proporcional<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoFeriadoProporcional>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(
            consultas.calcular_feriado_proporcional(&c.fecha_termino, &datos_de_feriado(c.datos)),
        ),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con fecha_termino, meses, dias y remuneracion_diaria, y opcional dias_feriado_anual y feriado_pendiente",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/finiquito/calcular",
    request_body = CuerpoFiniquito,
    responses(
        (status = 200, body = Respuesta<CalculoFiniquito>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "FECHA_FUERA_DE_RANGO o PARAMETRO_NO_VIGENTE"),
        (status = 503, body = Fallo, description = "FUENTE_NO_DISPONIBLE: no hay UF")
    )
)]
pub async fn calcular_finiquito<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoFiniquito>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => {
            let solicitud = SolicitudFiniquito {
                fecha_inicio: c.fecha_inicio,
                fecha_termino: c.fecha_termino,
                fecha_pago: c.fecha_pago,
                base_indemnizatoria: c.base_indemnizatoria.como_texto(),
                aviso_30_dias: c.aviso_30_dias,
                causal: c.causal,
                tipo_contrato: c.tipo_contrato,
                trabajadora_casa_particular: c.trabajadora_casa_particular,
                indemnizacion_pactada: c.indemnizacion_pactada,
                feriado: c.feriado.map(datos_de_feriado),
                remuneraciones_pendientes: c
                    .remuneraciones_pendientes
                    .map(|monto| monto.como_texto()),
            };
            responder(consultas.calcular_finiquito(&solicitud).await)
        }
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con fecha_inicio, fecha_termino, fecha_pago, base_indemnizatoria, aviso_30_dias, causal, tipo_contrato, trabajadora_casa_particular e indemnizacion_pactada",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/recordatorios/crear",
    request_body = CuerpoRecordatorio,
    responses(
        (status = 200, body = Respuesta<Recordatorio>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "FECHA_FUERA_DE_RANGO: no hay feriados del año para ajustar")
    )
)]
pub async fn crear_recordatorio<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoRecordatorio>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(consultas.crear_recordatorio(
            &c.titulo,
            &c.fecha,
            c.dias_aviso,
            &c.ajuste,
            c.descripcion.as_deref(),
        )),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con titulo, fecha, dias_aviso, ajuste y, opcional, descripcion",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/permiso-circulacion/calcular",
    request_body = CuerpoPermisoCirculacion,
    responses(
        (status = 200, body = Respuesta<CalculoPermisoCirculacion>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO"),
        (status = 404, body = Fallo, description = "PARAMETRO_NO_VIGENTE: la UTM de enero no está publicada o no hay escala para el año"),
        (status = 503, body = Fallo, description = "FUENTE_NO_DISPONIBLE")
    )
)]
pub async fn calcular_permiso_circulacion<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoPermisoCirculacion>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => responder(
            consultas
                .calcular_permiso_circulacion(&c.tasacion_fiscal.como_texto(), c.anio)
                .await,
        ),
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con tasacion_fiscal y anio",
        )),
    }
}

#[utoipa::path(
    post,
    path = "/v1/montos/en-palabras",
    request_body = CuerpoMontoEnPalabras,
    responses(
        (status = 200, body = Respuesta<MontoEnPalabras>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO")
    )
)]
pub async fn monto_en_palabras<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    cuerpo: Result<Json<CuerpoMontoEnPalabras>, JsonRejection>,
) -> Response {
    match cuerpo {
        Ok(Json(c)) => {
            responder(consultas.monto_en_palabras(&c.monto.como_texto(), c.moneda.as_deref()))
        }
        Err(_) => rechazo(Fallo::parametro_invalido(
            "el cuerpo debe ser un JSON con monto y, opcional, moneda",
        )),
    }
}

#[utoipa::path(
    get,
    path = "/v1/revision-tecnica/mes",
    params(ParametrosMesRevision),
    responses(
        (status = 200, body = Respuesta<ConsultaMesRevision>),
        (status = 400, body = Fallo, description = "PARAMETRO_INVALIDO")
    )
)]
pub async fn consultar_mes_revision<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosMesRevision>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.consultar_mes_revision(&p.ultimo_digito, p.fecha.as_deref())),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/comunas/buscar",
    params(ParametrosTexto),
    responses((status = 200, body = Respuesta<BusquedaComunas>), (status = 400, body = Fallo))
)]
pub async fn buscar_comuna<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosTexto>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.buscar_comuna(&p.texto)),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/v1/comunas",
    params(ParametrosRegion),
    responses((status = 200, body = Respuesta<ListaComunas>), (status = 400, body = Fallo))
)]
pub async fn listar_comunas<F: FuenteIndicadores>(
    State(consultas): Estado<F>,
    parametros: Parametros<ParametrosRegion>,
) -> Response {
    match leer(parametros) {
        Ok(p) => responder(consultas.listar_comunas(&p.region)),
        Err(respuesta) => respuesta,
    }
}

#[utoipa::path(
    get,
    path = "/metrics",
    responses((status = 200, body = String, content_type = "text/plain", description = "Contadores en formato Prometheus"))
)]
pub async fn metricas<F: FuenteIndicadores>(State(consultas): Estado<F>) -> Response {
    (
        [(CONTENT_TYPE, "text/plain; version=0.0.4")],
        consultas.metricas().en_formato_prometheus(),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/health",
    security(()),
    responses((status = 200, description = "El servicio está en marcha"))
)]
pub async fn salud() -> Response {
    Json(json!({"estado": "ok", "version": env!("CARGO_PKG_VERSION")})).into_response()
}

pub fn router_rest<F: FuenteIndicadores + Send + 'static>(consultas: Arc<Consultas<F>>) -> Router {
    Router::new()
        .route("/v1/rut/validar", get(validar_rut::<F>))
        .route("/v1/indicadores/{codigo}", get(obtener_indicador::<F>))
        .route("/v1/conversiones", get(convertir_monto::<F>))
        .route("/v1/feriados/consultar", get(es_feriado::<F>))
        .route("/v1/feriados/{anio}", get(listar_feriados::<F>))
        .route("/v1/dias-habiles/consultar", get(es_dia_habil::<F>))
        .route("/v1/dias-habiles/sumar", get(sumar_dias_habiles::<F>))
        .route("/v1/honorarios/calcular", post(calcular_honorarios::<F>))
        .route("/v1/horas-extra/calcular", post(calcular_hora_extra::<F>))
        .route("/v1/ipc/reajustar", post(reajustar_por_ipc::<F>))
        .route(
            "/v1/gratificacion/calcular",
            post(calcular_gratificacion::<F>),
        )
        .route(
            "/v1/feriado-proporcional/calcular",
            post(calcular_feriado_proporcional::<F>),
        )
        .route("/v1/finiquito/calcular", post(calcular_finiquito::<F>))
        .route("/v1/recordatorios/crear", post(crear_recordatorio::<F>))
        .route(
            "/v1/permiso-circulacion/calcular",
            post(calcular_permiso_circulacion::<F>),
        )
        .route("/v1/revision-tecnica/mes", get(consultar_mes_revision::<F>))
        .route("/v1/montos/en-palabras", post(monto_en_palabras::<F>))
        .route("/v1/comunas/buscar", get(buscar_comuna::<F>))
        .route("/v1/comunas", get(listar_comunas::<F>))
        .route("/metrics", get(metricas::<F>))
        .with_state(consultas)
}

pub fn router_publico() -> Router {
    Router::new()
        .route("/health", get(salud))
        .route("/openapi.json", get(|| async { Json(documento_openapi()) }))
}
