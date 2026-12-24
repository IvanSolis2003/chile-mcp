use std::sync::Arc;

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chile_core::consultas::{Consultas, Fallo, Respuesta};
use chile_core::feriados::{ConsultaFeriado, DiaHabil, ListaFeriados, SumaDiasHabiles};
use chile_core::gratificacion::CalculoGratificacion;
use chile_core::honorarios::CalculoHonorarios;
use chile_core::hora_extra::CalculoHoraExtra;
use chile_core::indicadores::{Conversion, FuenteIndicadores, ValorIndicador};
use chile_core::reajuste::CalculoReajuste;
use chile_core::recordatorio::Recordatorio;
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
        .route("/v1/recordatorios/crear", post(crear_recordatorio::<F>))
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
