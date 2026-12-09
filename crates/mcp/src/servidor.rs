use std::fmt::Display;
use std::str::FromStr;
use std::sync::Arc;

use chile_core::feriados::{self, Calendario};
use chile_core::indicadores::{self, FuenteIndicadores, Unidad};
use chile_core::{rut, territorio};
use chrono::{NaiveDate, Utc};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

const INSTRUCCIONES: &str = "Datos y cálculos de Chile: validación de RUT, indicadores económicos (UF, UTM, dólar, euro, IPC), conversión de montos, feriados, días hábiles y comunas. Toda respuesta incluye fuente y consultado_en; los errores traen un código estable (RUT_INVALIDO, FECHA_FUERA_DE_RANGO, FUENTE_NO_DISPONIBLE, PARAMETRO_INVALIDO).";

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosRut {
    /// RUT a validar, con o sin puntos y guion, por ejemplo "12.345.678-5" o "123456785".
    rut: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosIndicador {
    /// Indicador: uf, utm, dolar, euro o ipc.
    indicador: String,
    /// Fecha en formato AAAA-MM-DD. Si se omite, se usa hoy en Chile.
    fecha: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
enum Monto {
    Numero(serde_json::Number),
    Texto(String),
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosConversion {
    /// Monto a convertir, como número o texto decimal con punto, por ejemplo 1500000.50.
    monto: Monto,
    /// Unidad de origen: CLP, UF, UTM, USD o EUR.
    de: String,
    /// Unidad de destino: CLP, UF, UTM, USD o EUR.
    a: String,
    /// Fecha de la tasa en formato AAAA-MM-DD. Si se omite, se usa hoy en Chile.
    fecha: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosFecha {
    /// Fecha en formato AAAA-MM-DD.
    fecha: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosAnio {
    /// Año con datos disponibles, por ejemplo 2026.
    anio: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosDiaHabil {
    /// Fecha en formato AAAA-MM-DD.
    fecha: String,
    /// Calendario: lunes_a_viernes (por defecto) o lunes_a_sabado.
    calendario: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosSumaDiasHabiles {
    /// Fecha inicial en formato AAAA-MM-DD.
    fecha: String,
    /// Cantidad de días hábiles a sumar; un número negativo resta.
    dias: i64,
    /// Calendario: lunes_a_viernes (por defecto) o lunes_a_sabado.
    calendario: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosTexto {
    /// Nombre de la comuna, tolera tildes, mayúsculas y un error de tipeo.
    texto: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosRegion {
    /// Región por nombre, alias o código, por ejemplo "Maule", "VII" o "07".
    region: String,
}

fn exito<T: Serialize>(valor: &T) -> CallToolResult {
    match serde_json::to_value(valor) {
        Ok(valor) => CallToolResult::structured(valor),
        Err(_) => fallo("DATOS_INVALIDOS", "no se pudo armar la respuesta"),
    }
}

fn fallo(codigo: &str, mensaje: impl Display) -> CallToolResult {
    CallToolResult::structured_error(json!({"codigo": codigo, "mensaje": mensaje.to_string()}))
}

fn convertir<T: Serialize, E: Display>(
    herramienta: &str,
    resultado: Result<T, E>,
    codigo: impl Fn(&E) -> &'static str,
) -> CallToolResult {
    match resultado {
        Ok(valor) => exito(&valor),
        Err(error) => {
            let codigo = codigo(&error);
            tracing::warn!(herramienta, codigo, "consulta con error");
            fallo(codigo, error)
        }
    }
}

fn error_indicador(error: indicadores::ErrorIndicador) -> CallToolResult {
    fallo(error.codigo(), error)
}

fn leer_fecha(texto: &str) -> Result<NaiveDate, CallToolResult> {
    texto.trim().parse().map_err(|_| {
        fallo(
            "PARAMETRO_INVALIDO",
            format!("la fecha '{texto}' no tiene el formato AAAA-MM-DD"),
        )
    })
}

fn leer_fecha_opcional(texto: Option<&str>) -> Result<Option<NaiveDate>, CallToolResult> {
    texto.map(leer_fecha).transpose()
}

fn leer_monto(monto: &Monto) -> Result<Decimal, CallToolResult> {
    let texto = match monto {
        Monto::Numero(numero) => numero.to_string(),
        Monto::Texto(texto) => texto.trim().to_string(),
    };

    Decimal::from_str(&texto)
        .or_else(|_| Decimal::from_scientific(&texto))
        .map_err(|_| {
            fallo(
                "PARAMETRO_INVALIDO",
                format!("el monto '{texto}' no es un número"),
            )
        })
}

fn leer_calendario(texto: Option<&str>) -> Result<Calendario, CallToolResult> {
    texto
        .map_or(Ok(Calendario::default()), Calendario::from_str)
        .map_err(|error| fallo(error.codigo(), error))
}

#[derive(Debug)]
pub struct ServidorChile<F> {
    fuente: Arc<F>,
    tool_router: ToolRouter<Self>,
}

impl<F> Clone for ServidorChile<F> {
    fn clone(&self) -> Self {
        Self {
            fuente: Arc::clone(&self.fuente),
            tool_router: self.tool_router.clone(),
        }
    }
}

#[tool_router]
impl<F: FuenteIndicadores + Send + 'static> ServidorChile<F> {
    pub fn nuevo(fuente: Arc<F>) -> Self {
        Self {
            fuente,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "validar_rut",
        description = "Valida un RUT chileno con el dígito verificador (módulo 11) y lo devuelve normalizado. Si el dígito no corresponde, responde RUT_INVALIDO con el dígito esperado.",
        annotations(read_only_hint = true)
    )]
    async fn validar_rut(
        &self,
        Parameters(parametros): Parameters<ParametrosRut>,
    ) -> CallToolResult {
        if let Ok(rut) = rut::validar(&parametros.rut) {
            tracing::info!(herramienta = "validar_rut", rut = %rut.enmascarado(), "consulta");
        }

        convertir(
            "validar_rut",
            rut::validar_rut(&parametros.rut, Utc::now()),
            rut::ErrorRut::codigo,
        )
    }

    #[tool(
        name = "obtener_indicador",
        description = "Entrega el valor de un indicador económico de Chile (UF, UTM, dólar, euro o IPC) para hoy o para una fecha, con su fuente y la fecha de vigencia.",
        annotations(read_only_hint = true)
    )]
    async fn obtener_indicador(
        &self,
        Parameters(parametros): Parameters<ParametrosIndicador>,
    ) -> CallToolResult {
        tracing::info!(herramienta = "obtener_indicador", indicador = %parametros.indicador, "consulta");
        let fecha = match leer_fecha_opcional(parametros.fecha.as_deref()) {
            Ok(fecha) => fecha,
            Err(error) => return error,
        };
        let indicador = match parametros.indicador.parse() {
            Ok(indicador) => indicador,
            Err(error) => return error_indicador(error),
        };

        convertir(
            "obtener_indicador",
            indicadores::obtener_indicador(self.fuente.as_ref(), indicador, fecha, Utc::now())
                .await,
            indicadores::ErrorIndicador::codigo,
        )
    }

    #[tool(
        name = "convertir_monto",
        description = "Convierte un monto entre CLP, UF, UTM, USD y EUR usando el valor del indicador de la fecha pedida (hoy si se omite). Devuelve el resultado y las tasas usadas.",
        annotations(read_only_hint = true)
    )]
    async fn convertir_monto(
        &self,
        Parameters(parametros): Parameters<ParametrosConversion>,
    ) -> CallToolResult {
        tracing::info!(herramienta = "convertir_monto", de = %parametros.de, a = %parametros.a, "consulta");
        let fecha = match leer_fecha_opcional(parametros.fecha.as_deref()) {
            Ok(fecha) => fecha,
            Err(error) => return error,
        };
        let monto = match leer_monto(&parametros.monto) {
            Ok(monto) => monto,
            Err(error) => return error,
        };
        let (de, a) = match (
            parametros.de.parse::<Unidad>(),
            parametros.a.parse::<Unidad>(),
        ) {
            (Ok(de), Ok(a)) => (de, a),
            (Err(error), _) | (_, Err(error)) => {
                return error_indicador(error);
            }
        };

        convertir(
            "convertir_monto",
            indicadores::convertir_monto(self.fuente.as_ref(), monto, de, a, fecha, Utc::now())
                .await,
            indicadores::ErrorIndicador::codigo,
        )
    }

    #[tool(
        name = "es_feriado",
        description = "Indica si una fecha es feriado nacional en Chile y, si lo es, su nombre, tipo y leyes. No considera feriados regionales ni comunales.",
        annotations(read_only_hint = true)
    )]
    async fn es_feriado(
        &self,
        Parameters(parametros): Parameters<ParametrosFecha>,
    ) -> CallToolResult {
        tracing::info!(herramienta = "es_feriado", "consulta");
        match leer_fecha(&parametros.fecha) {
            Ok(fecha) => convertir(
                "es_feriado",
                feriados::es_feriado(fecha, Utc::now()),
                feriados::ErrorFeriado::codigo,
            ),
            Err(error) => error,
        }
    }

    #[tool(
        name = "listar_feriados",
        description = "Lista los feriados nacionales de un año en Chile (hay datos para 2026 y 2027).",
        annotations(read_only_hint = true)
    )]
    async fn listar_feriados(
        &self,
        Parameters(parametros): Parameters<ParametrosAnio>,
    ) -> CallToolResult {
        tracing::info!(
            herramienta = "listar_feriados",
            anio = parametros.anio,
            "consulta"
        );
        convertir(
            "listar_feriados",
            feriados::listar_feriados(parametros.anio, Utc::now()),
            feriados::ErrorFeriado::codigo,
        )
    }

    #[tool(
        name = "es_dia_habil",
        description = "Indica si una fecha es día hábil en Chile según el calendario (lunes_a_viernes o lunes_a_sabado), con el motivo si no lo es. Cálculo orientativo, no es asesoría legal.",
        annotations(read_only_hint = true)
    )]
    async fn es_dia_habil(
        &self,
        Parameters(parametros): Parameters<ParametrosDiaHabil>,
    ) -> CallToolResult {
        tracing::info!(herramienta = "es_dia_habil", "consulta");
        let fecha = match leer_fecha(&parametros.fecha) {
            Ok(fecha) => fecha,
            Err(error) => return error,
        };
        let calendario = match leer_calendario(parametros.calendario.as_deref()) {
            Ok(calendario) => calendario,
            Err(error) => return error,
        };

        convertir(
            "es_dia_habil",
            feriados::es_dia_habil(fecha, calendario, Utc::now()),
            feriados::ErrorFeriado::codigo,
        )
    }

    #[tool(
        name = "sumar_dias_habiles",
        description = "Suma o resta días hábiles a una fecha en Chile, saltando fines de semana y feriados nacionales según el calendario. Cálculo orientativo, no es asesoría legal.",
        annotations(read_only_hint = true)
    )]
    async fn sumar_dias_habiles(
        &self,
        Parameters(parametros): Parameters<ParametrosSumaDiasHabiles>,
    ) -> CallToolResult {
        tracing::info!(
            herramienta = "sumar_dias_habiles",
            dias = parametros.dias,
            "consulta"
        );
        let fecha = match leer_fecha(&parametros.fecha) {
            Ok(fecha) => fecha,
            Err(error) => return error,
        };
        let calendario = match leer_calendario(parametros.calendario.as_deref()) {
            Ok(calendario) => calendario,
            Err(error) => return error,
        };

        convertir(
            "sumar_dias_habiles",
            feriados::sumar_dias_habiles(fecha, parametros.dias, calendario, Utc::now()),
            feriados::ErrorFeriado::codigo,
        )
    }

    #[tool(
        name = "buscar_comuna",
        description = "Busca comunas de Chile por nombre, tolerando tildes, mayúsculas y un error de tipeo. Devuelve código, provincia, región y coordenadas.",
        annotations(read_only_hint = true)
    )]
    async fn buscar_comuna(
        &self,
        Parameters(parametros): Parameters<ParametrosTexto>,
    ) -> CallToolResult {
        tracing::info!(herramienta = "buscar_comuna", "consulta");
        convertir(
            "buscar_comuna",
            territorio::buscar_comuna(&parametros.texto, Utc::now()),
            territorio::ErrorTerritorio::codigo,
        )
    }

    #[tool(
        name = "listar_comunas",
        description = "Lista las comunas de una región de Chile, indicada por nombre, alias o código.",
        annotations(read_only_hint = true)
    )]
    async fn listar_comunas(
        &self,
        Parameters(parametros): Parameters<ParametrosRegion>,
    ) -> CallToolResult {
        tracing::info!(herramienta = "listar_comunas", "consulta");
        convertir(
            "listar_comunas",
            territorio::listar_comunas(&parametros.region, Utc::now()),
            territorio::ErrorTerritorio::codigo,
        )
    }
}

#[tool_handler(router = self.tool_router)]
impl<F: FuenteIndicadores + Send + 'static> ServerHandler for ServidorChile<F> {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("chile-mcp", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCCIONES)
    }
}
