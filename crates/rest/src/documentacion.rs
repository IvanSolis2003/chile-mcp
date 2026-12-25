use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::rutas;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "chile-mcp",
        description = "Datos y cálculos de Chile: RUT, indicadores económicos, feriados, días hábiles, comunas y retención de honorarios, horas extra, reajuste por IPC, gratificación legal, feriado proporcional y finiquito (experimentales), recordatorios de calendario (.ics), permiso de circulación, mes de revisión técnica y monto en palabras. Toda respuesta incluye fuente y consultado_en."
    ),
    paths(
        rutas::validar_rut,
        rutas::obtener_indicador,
        rutas::convertir_monto,
        rutas::es_feriado,
        rutas::listar_feriados,
        rutas::es_dia_habil,
        rutas::sumar_dias_habiles,
        rutas::calcular_honorarios,
        rutas::calcular_hora_extra,
        rutas::reajustar_por_ipc,
        rutas::calcular_gratificacion,
        rutas::calcular_feriado_proporcional,
        rutas::calcular_finiquito,
        rutas::crear_recordatorio,
        rutas::calcular_permiso_circulacion,
        rutas::consultar_mes_revision,
        rutas::monto_en_palabras,
        rutas::buscar_comuna,
        rutas::listar_comunas,
        rutas::metricas,
        rutas::salud,
    ),
    security(("token" = [])),
    modifiers(&Seguridad)
)]
struct Documento;

struct Seguridad;

impl Modify for Seguridad {
    fn modify(&self, documento: &mut utoipa::openapi::OpenApi) {
        documento
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme(
                "token",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
    }
}

pub fn documento_openapi() -> utoipa::openapi::OpenApi {
    Documento::openapi()
}
