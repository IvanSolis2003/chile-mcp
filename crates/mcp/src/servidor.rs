use std::sync::Arc;

use chile_core::consultas::{Consultas, DatosFeriadoTexto, Fallo, SolicitudFiniquito};
use chile_core::indicadores::FuenteIndicadores;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

const INSTRUCCIONES: &str = "Datos y cálculos de Chile: validación de RUT, indicadores económicos (UF, UTM, dólar, euro, IPC), conversión de montos, feriados, días hábiles, comunas, retención de boletas de honorarios, horas extra, reajuste por IPC, gratificación legal, permiso de circulación, mes de revisión técnica y monto en palabras. Toda respuesta incluye fuente y consultado_en; los errores traen un código estable (RUT_INVALIDO, FECHA_FUERA_DE_RANGO, FUENTE_NO_DISPONIBLE, PARAMETRO_INVALIDO, PARAMETRO_NO_VIGENTE, IPC_NO_PUBLICADO).";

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

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosHonorarios {
    /// Monto en pesos enteros, como número o texto, por ejemplo 800000.
    monto: Monto,
    /// Qué es el monto: bruto (lo que se cobra) o liquido (lo que se quiere recibir).
    tipo_monto: String,
    /// Fecha de emisión de la boleta en formato AAAA-MM-DD; define la tasa de retención.
    fecha_emision: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosPermisoCirculacion {
    /// Tasación fiscal del vehículo en pesos enteros, como número o texto, por ejemplo 8000000. Se consulta en el SII.
    tasacion_fiscal: Monto,
    /// Año del permiso, por ejemplo 2026; define la UTM de enero que se usa.
    anio: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosMontoEnPalabras {
    /// Monto entero de 1 a 999999999999, como número o texto, por ejemplo 1521000.
    monto: Monto,
    /// Moneda: CLP (por defecto), USD o EUR.
    moneda: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosMesRevision {
    /// Último dígito de la patente, de 0 a 9, como número o texto. No envíes la patente completa.
    ultimo_digito: Monto,
    /// Fecha de referencia en formato AAAA-MM-DD. Si se omite, se usa hoy en Chile.
    fecha: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosHoraExtra {
    /// Sueldo mensual pactado en pesos enteros, como número o texto.
    sueldo_mensual: Monto,
    /// Jornada semanal en horas. Debe ser la jornada máxima vigente en la fecha (42 desde el 26-04-2026).
    jornada_semanal: Monto,
    /// Horas extra trabajadas; los minutos van como fracción de hora, por ejemplo 1.5.
    horas_extra: Monto,
    /// Fecha en que se hicieron las horas extra, en formato AAAA-MM-DD.
    fecha: String,
    /// Recargo como fracción del valor de la hora: 0.5 es 50 %, que es el mínimo y el valor por defecto.
    recargo: Option<Monto>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosReajuste {
    /// Monto a reajustar en pesos enteros, como número o texto.
    monto: Monto,
    /// Mes del monto original en formato AAAA-MM, por ejemplo "2025-07".
    mes_inicial: String,
    /// Mes hasta el que se reajusta en formato AAAA-MM, por ejemplo "2026-07".
    mes_final: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosGratificacion {
    /// Modalidad mensual (referencia no oficial): remuneración mensual en pesos enteros. Va junto con fecha.
    remuneracion_mensual: Option<Monto>,
    /// Modalidad mensual: fecha en formato AAAA-MM-DD; define el ingreso mínimo del tope.
    fecha: Option<String>,
    /// Modalidad anual: total de remuneraciones devengadas en el año, en pesos enteros. Va junto con anio.
    remuneraciones_anuales: Option<Monto>,
    /// Modalidad anual: año de la gratificación, por ejemplo 2026; el tope usa el ingreso mínimo al 31 de diciembre.
    anio: Option<i32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosRecordatorio {
    /// Título del evento, hasta 200 caracteres.
    titulo: String,
    /// Fecha del vencimiento en formato AAAA-MM-DD.
    fecha: String,
    /// Días corridos antes de la fecha en que suena la alarma, de 0 a 30.
    dias_aviso: i64,
    /// Qué hacer si la fecha no es día hábil: ninguno, habil_anterior o habil_siguiente.
    ajuste: String,
    /// Texto opcional del evento, hasta 2000 caracteres.
    descripcion: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosDatosFeriado {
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

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosFeriadoProporcional {
    /// Último día del contrato en formato AAAA-MM-DD; el cómputo parte al día siguiente.
    fecha_termino: String,
    #[serde(flatten)]
    datos: ParametrosDatosFeriado,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ParametrosFiniquito {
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
    feriado: Option<ParametrosDatosFeriado>,
    /// Remuneraciones pendientes de pago en pesos enteros; 0 por defecto.
    remuneraciones_pendientes: Option<Monto>,
}

fn datos_de_feriado(parametros: ParametrosDatosFeriado) -> DatosFeriadoTexto {
    DatosFeriadoTexto {
        meses: parametros.meses,
        dias: parametros.dias,
        dias_feriado_anual: parametros
            .dias_feriado_anual
            .map(|monto| monto.como_texto()),
        feriado_pendiente: parametros.feriado_pendiente.map(|monto| monto.como_texto()),
        remuneracion_diaria: parametros.remuneracion_diaria.como_texto(),
    }
}

impl Monto {
    fn como_texto(&self) -> String {
        match self {
            Self::Numero(numero) => numero.to_string(),
            Self::Texto(texto) => texto.clone(),
        }
    }
}

fn responder<T: Serialize>(resultado: Result<T, Fallo>) -> CallToolResult {
    let (valor, es_error) = match resultado {
        Ok(valor) => (serde_json::to_value(valor), false),
        Err(fallo) => (serde_json::to_value(fallo), true),
    };

    match (valor, es_error) {
        (Ok(valor), false) => CallToolResult::structured(valor),
        (Ok(valor), true) => CallToolResult::structured_error(valor),
        (Err(_), _) => CallToolResult::structured_error(
            json!({"codigo": "DATOS_INVALIDOS", "mensaje": "no se pudo armar la respuesta"}),
        ),
    }
}

#[derive(Debug)]
pub struct ServidorChile<F> {
    consultas: Arc<Consultas<F>>,
    tool_router: ToolRouter<Self>,
}

impl<F> Clone for ServidorChile<F> {
    fn clone(&self) -> Self {
        Self {
            consultas: Arc::clone(&self.consultas),
            tool_router: self.tool_router.clone(),
        }
    }
}

#[tool_router]
impl<F: FuenteIndicadores + Send + 'static> ServidorChile<F> {
    pub fn nuevo(consultas: Arc<Consultas<F>>) -> Self {
        Self {
            consultas,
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
        responder(self.consultas.validar_rut(&parametros.rut))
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
        responder(
            self.consultas
                .obtener_indicador(&parametros.indicador, parametros.fecha.as_deref())
                .await,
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
        responder(
            self.consultas
                .convertir_monto(
                    &parametros.monto.como_texto(),
                    &parametros.de,
                    &parametros.a,
                    parametros.fecha.as_deref(),
                )
                .await,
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
        responder(self.consultas.es_feriado(&parametros.fecha))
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
        responder(self.consultas.listar_feriados(parametros.anio))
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
        responder(
            self.consultas
                .es_dia_habil(&parametros.fecha, parametros.calendario.as_deref()),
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
        responder(self.consultas.sumar_dias_habiles(
            &parametros.fecha,
            parametros.dias,
            parametros.calendario.as_deref(),
        ))
    }

    #[tool(
        name = "calcular_honorarios",
        description = "Calcula la retención de una boleta de honorarios en Chile: de un monto bruto entrega retención y líquido, y de un líquido entrega el bruto necesario. La tasa depende de la fecha de emisión. Incluye el desglose paso a paso. La retención es un anticipo, no el impuesto final; cálculo orientativo, no es asesoría tributaria.",
        annotations(read_only_hint = true)
    )]
    async fn calcular_honorarios(
        &self,
        Parameters(parametros): Parameters<ParametrosHonorarios>,
    ) -> CallToolResult {
        responder(self.consultas.calcular_honorarios(
            &parametros.monto.como_texto(),
            &parametros.tipo_monto,
            &parametros.fecha_emision,
        ))
    }

    #[tool(
        name = "calcular_hora_extra",
        description = "Calcula el valor de la hora ordinaria, el de la hora extra y el total a pagar por horas extra de un trabajador con sueldo mensual en Chile, con el método de la Dirección del Trabajo (sueldo ÷ 30 × 28 ÷ (4 × jornada)) y recargo mínimo de 50 %. Solo acepta la jornada máxima vigente en la fecha. Incluye el desglose paso a paso; cálculo orientativo, no es asesoría laboral.",
        annotations(read_only_hint = true)
    )]
    async fn calcular_hora_extra(
        &self,
        Parameters(parametros): Parameters<ParametrosHoraExtra>,
    ) -> CallToolResult {
        responder(
            self.consultas.calcular_hora_extra(
                &parametros.sueldo_mensual.como_texto(),
                &parametros.jornada_semanal.como_texto(),
                &parametros.horas_extra.como_texto(),
                &parametros.fecha,
                parametros
                    .recargo
                    .map(|recargo| recargo.como_texto())
                    .as_deref(),
            ),
        )
    }

    #[tool(
        name = "reajustar_por_ipc",
        description = "Reajusta un monto en pesos por la variación del IPC entre dos meses (AAAA-MM) usando el índice general del IPC del INE, con la variación redondeada a un decimal como la publica el INE. Devuelve monto reajustado, diferencia, variación e índices. Si el mes final aún no se publica responde IPC_NO_PUBLICADO con el último mes disponible. El contrato define qué meses comparar; cálculo orientativo, no es asesoría legal.",
        annotations(read_only_hint = true)
    )]
    async fn reajustar_por_ipc(
        &self,
        Parameters(parametros): Parameters<ParametrosReajuste>,
    ) -> CallToolResult {
        responder(
            self.consultas
                .reajustar_por_ipc(
                    &parametros.monto.como_texto(),
                    &parametros.mes_inicial,
                    &parametros.mes_final,
                )
                .await,
        )
    }

    #[tool(
        name = "calcular_gratificacion",
        description = "Calcula la gratificación legal de la modalidad del artículo 50 del Código del Trabajo en Chile: el menor valor entre el 25 % de lo devengado y 4,75 ingresos mínimos. Modalidad anual (remuneraciones_anuales y anio): usa el ingreso mínimo vigente al 31 de diciembre. Modalidad mensual (remuneracion_mensual y fecha): referencia NO oficial, con el tope anual dividido en 12. Indica si se aplicó el tope e incluye el desglose; cálculo orientativo, no es asesoría laboral.",
        annotations(read_only_hint = true)
    )]
    async fn calcular_gratificacion(
        &self,
        Parameters(parametros): Parameters<ParametrosGratificacion>,
    ) -> CallToolResult {
        responder(
            self.consultas.calcular_gratificacion(
                parametros
                    .remuneracion_mensual
                    .map(|monto| monto.como_texto())
                    .as_deref(),
                parametros.fecha.as_deref(),
                parametros
                    .remuneraciones_anuales
                    .map(|monto| monto.como_texto())
                    .as_deref(),
                parametros.anio,
            ),
        )
    }

    #[tool(
        name = "calcular_feriado_proporcional",
        description = "EXPERIMENTAL. Calcula el feriado proporcional que se paga al término de un contrato en Chile con el método de la Dirección del Trabajo: días hábiles de feriado por mes (feriado anual ÷ 12) y por día suelto (÷ 30), contados desde el día siguiente al término sumando sábados, domingos y festivos; el sábado es siempre inhábil y una fracción de día pasa al siguiente día hábil. Multiplica los días por la remuneración diaria que se informa. Incluye el desglose; estimación pendiente de revisión profesional, no es asesoría laboral.",
        annotations(read_only_hint = true)
    )]
    async fn calcular_feriado_proporcional(
        &self,
        Parameters(parametros): Parameters<ParametrosFeriadoProporcional>,
    ) -> CallToolResult {
        responder(self.consultas.calcular_feriado_proporcional(
            &parametros.fecha_termino,
            &datos_de_feriado(parametros.datos),
        ))
    }

    #[tool(
        name = "calcular_finiquito",
        description = "EXPERIMENTAL. Estima el finiquito por término de contrato por necesidades de la empresa (artículo 161) en Chile: indemnización por años de servicio (30 días de remuneración por año y fracción superior a seis meses, máximo 330 días), indemnización sustitutiva del aviso previo si no hubo aviso con 30 días, feriado proporcional y remuneraciones pendientes, con la base limitada a 90 UF del último día del mes anterior al pago. Muestra cada componente por separado. Rechaza otras causales, contratos anteriores al 14-08-1981, trabajadoras de casa particular, obra o faena y topes pactados. No descuenta seguro de cesantía, cotizaciones ni préstamos; estimación pendiente de revisión profesional, no es asesoría laboral.",
        annotations(read_only_hint = true)
    )]
    async fn calcular_finiquito(
        &self,
        Parameters(parametros): Parameters<ParametrosFiniquito>,
    ) -> CallToolResult {
        let solicitud = SolicitudFiniquito {
            fecha_inicio: parametros.fecha_inicio,
            fecha_termino: parametros.fecha_termino,
            fecha_pago: parametros.fecha_pago,
            base_indemnizatoria: parametros.base_indemnizatoria.como_texto(),
            aviso_30_dias: parametros.aviso_30_dias,
            causal: parametros.causal,
            tipo_contrato: parametros.tipo_contrato,
            trabajadora_casa_particular: parametros.trabajadora_casa_particular,
            indemnizacion_pactada: parametros.indemnizacion_pactada,
            feriado: parametros.feriado.map(datos_de_feriado),
            remuneraciones_pendientes: parametros
                .remuneraciones_pendientes
                .map(|monto| monto.como_texto()),
        };
        responder(self.consultas.calcular_finiquito(&solicitud).await)
    }

    #[tool(
        name = "crear_recordatorio",
        description = "Genera un evento de calendario de día completo en formato iCalendar (.ics) con una alarma, para un vencimiento. Si la fecha cae en fin de semana o feriado nacional puede moverse al día hábil anterior o siguiente (ajuste). Devuelve fecha_original, fecha_final, motivo_del_ajuste, fecha_aviso y contenido_ics. No guarda ni envía nada: el archivo se importa en el calendario o lo usa un flujo. No considera feriados regionales ni comunales.",
        annotations(read_only_hint = true)
    )]
    async fn crear_recordatorio(
        &self,
        Parameters(parametros): Parameters<ParametrosRecordatorio>,
    ) -> CallToolResult {
        responder(self.consultas.crear_recordatorio(
            &parametros.titulo,
            &parametros.fecha,
            parametros.dias_aviso,
            &parametros.ajuste,
            parametros.descripcion.as_deref(),
        ))
    }

    #[tool(
        name = "calcular_permiso_circulacion",
        description = "Calcula el valor del permiso de circulación de un vehículo liviano usado en Chile a partir de su tasación fiscal y el año, con la escala progresiva y acumulativa del SII en UTM de enero del año (1 %, 2 %, 3 %, 4 % y 4,5 % por tramos) y un mínimo de media UTM. Incluye el desglose por tramo. No cubre vehículos nuevos, pesados, eléctricos con beneficio ni pagos atrasados; la tasación fiscal se consulta en el SII. Cálculo orientativo: el monto final lo fija el municipio.",
        annotations(read_only_hint = true)
    )]
    async fn calcular_permiso_circulacion(
        &self,
        Parameters(parametros): Parameters<ParametrosPermisoCirculacion>,
    ) -> CallToolResult {
        responder(
            self.consultas
                .calcular_permiso_circulacion(
                    &parametros.tasacion_fiscal.como_texto(),
                    parametros.anio,
                )
                .await,
        )
    }

    #[tool(
        name = "consultar_mes_revision",
        description = "Indica en qué mes del año corresponde la revisión técnica de un vehículo en Chile según el último dígito de su patente (0 a 9), y el próximo turno desde una fecha. No pide la patente completa ni consulta el estado de ningún vehículo. Manda la fecha de vencimiento del certificado vigente; el calendario se contrastó con medios, no con la ficha oficial.",
        annotations(read_only_hint = true)
    )]
    async fn consultar_mes_revision(
        &self,
        Parameters(parametros): Parameters<ParametrosMesRevision>,
    ) -> CallToolResult {
        responder(self.consultas.consultar_mes_revision(
            &parametros.ultimo_digito.como_texto(),
            parametros.fecha.as_deref(),
        ))
    }

    #[tool(
        name = "monto_en_palabras",
        description = "Escribe un monto entero en palabras, en español de Chile y con apócope, por ejemplo 1521000 se escribe \"un millón quinientos veintiún mil pesos\". Acepta de 1 a 999.999.999.999 en CLP (por defecto), USD o EUR; no escribe decimales ni UF. Es una conversión de texto, no un documento legal.",
        annotations(read_only_hint = true)
    )]
    async fn monto_en_palabras(
        &self,
        Parameters(parametros): Parameters<ParametrosMontoEnPalabras>,
    ) -> CallToolResult {
        responder(
            self.consultas
                .monto_en_palabras(&parametros.monto.como_texto(), parametros.moneda.as_deref()),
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
        responder(self.consultas.buscar_comuna(&parametros.texto))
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
        responder(self.consultas.listar_comunas(&parametros.region))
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
