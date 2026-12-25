use std::sync::Arc;

use chile_core::consultas::Consultas;
use chile_core::indicadores::{ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Observacion};
use chile_mcp::ServidorChile;
use chrono::{DateTime, Datelike, NaiveDate};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};
use rust_decimal::Decimal;
use serde_json::{Value, json};

struct FuenteFija {
    disponible: bool,
}

impl FuenteIndicadores for FuenteFija {
    async fn leer(
        &self,
        indicador: Indicador,
        fecha: Option<NaiveDate>,
        hoy: NaiveDate,
    ) -> Result<Lectura, ErrorIndicador> {
        if !self.disponible {
            return Err(ErrorIndicador::FuenteNoDisponible(
                "sin conexión de prueba".to_string(),
            ));
        }
        let valor = match indicador {
            Indicador::Uf => Decimal::new(3_948_565, 2),
            Indicador::Utm => Decimal::new(69_000, 0),
            Indicador::Dolar => Decimal::new(900, 0),
            Indicador::Euro => Decimal::new(1_000, 0),
            Indicador::Ipc => Decimal::new(3, 1),
            Indicador::IpcIndice => return indice_ipc(fecha.unwrap_or(hoy)),
        };

        Ok(Lectura {
            observacion: Observacion {
                fecha: fecha.unwrap_or(hoy),
                valor,
            },
            fuente: "fija".to_string(),
            dato_en: DateTime::UNIX_EPOCH,
            dato_en_cache: false,
            aviso: None,
        })
    }
}

fn indice_ipc(mes: NaiveDate) -> Result<Lectura, ErrorIndicador> {
    let valor = match (mes.year(), mes.month()) {
        (2025, 7) => "108.62",
        (2025, 11) => "109.47",
        (2026, 7) => "112.45",
        (2026, 11) => "114.77",
        _ => {
            return Err(ErrorIndicador::FechaFueraDeRango {
                indicador: Indicador::IpcIndice.codigo(),
                fecha: mes,
            });
        }
    };

    Ok(Lectura {
        observacion: Observacion {
            fecha: mes,
            valor: valor.parse().unwrap(),
        },
        fuente: "fija".to_string(),
        dato_en: DateTime::UNIX_EPOCH,
        dato_en_cache: false,
        aviso: None,
    })
}

async fn cliente(disponible: bool) -> RunningService<RoleClient, ()> {
    let (servidor, cliente) = tokio::io::duplex(1 << 16);
    tokio::spawn(async move {
        if let Ok(servicio) =
            ServidorChile::nuevo(Arc::new(Consultas::nuevas(FuenteFija { disponible })))
                .serve(servidor)
                .await
        {
            let _ = servicio.waiting().await;
        }
    });

    ().serve(cliente).await.unwrap()
}

async fn llamar(
    cliente: &RunningService<RoleClient, ()>,
    herramienta: &'static str,
    argumentos: Value,
) -> CallToolResult {
    cliente
        .call_tool(
            CallToolRequestParams::new(herramienta)
                .with_arguments(argumentos.as_object().unwrap().clone()),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn la_bateria_compartida_da_los_mismos_resultados() {
    let bateria: Value = serde_json::from_str(include_str!("../../../pruebas/casos.json")).unwrap();
    let cliente = cliente(true).await;
    for caso in bateria["casos"].as_array().unwrap() {
        let nombre = caso["nombre"].as_str().unwrap();
        let resultado = cliente
            .call_tool(
                CallToolRequestParams::new(caso["herramienta"].as_str().unwrap().to_string())
                    .with_arguments(caso["entrada"].as_object().unwrap().clone()),
            )
            .await
            .unwrap();
        if let Some(codigo) = caso["error"].as_str() {
            assert_eq!(resultado.is_error, Some(true), "{nombre}: {resultado:?}");
            assert_eq!(contenido(&resultado)["codigo"], codigo, "{nombre}");
            assert!(contenido(&resultado)["mensaje"].is_string(), "{nombre}");
        } else {
            let datos = assert_exito(&resultado);
            for (ruta, esperado) in caso["esperado"].as_object().unwrap() {
                let recibido = ruta.split('.').fold(datos, |actual, parte| &actual[parte]);
                assert_eq!(recibido, esperado, "{nombre}: {ruta}");
            }
        }
    }
}

fn contenido(resultado: &CallToolResult) -> &Value {
    resultado.structured_content.as_ref().unwrap()
}

fn assert_exito(resultado: &CallToolResult) -> &Value {
    assert_eq!(resultado.is_error, Some(false), "{resultado:?}");
    let datos = contenido(resultado);
    assert!(
        datos["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(
        datos["limitaciones"]
            .as_str()
            .is_some_and(|texto| !texto.is_empty())
    );
    datos
}

fn assert_error<'a>(resultado: &'a CallToolResult, codigo: &str) -> &'a Value {
    assert_eq!(resultado.is_error, Some(true), "{resultado:?}");
    assert_eq!(contenido(resultado)["codigo"], codigo);
    assert!(contenido(resultado)["mensaje"].is_string());
    assert!(
        contenido(resultado)["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    contenido(resultado)
}

#[tokio::test]
async fn publica_las_diecinueve_herramientas_con_descripcion() {
    let cliente = cliente(true).await;
    let herramientas = cliente.list_all_tools().await.unwrap();

    let mut nombres: Vec<&str> = herramientas.iter().map(|h| h.name.as_ref()).collect();
    nombres.sort_unstable();
    assert_eq!(
        nombres,
        [
            "buscar_comuna",
            "calcular_feriado_proporcional",
            "calcular_finiquito",
            "calcular_gratificacion",
            "calcular_honorarios",
            "calcular_hora_extra",
            "calcular_permiso_circulacion",
            "consultar_mes_revision",
            "convertir_monto",
            "crear_recordatorio",
            "es_dia_habil",
            "es_feriado",
            "listar_comunas",
            "listar_feriados",
            "monto_en_palabras",
            "obtener_indicador",
            "reajustar_por_ipc",
            "sumar_dias_habiles",
            "validar_rut",
        ]
    );
    for herramienta in &herramientas {
        assert!(
            herramienta
                .description
                .as_deref()
                .is_some_and(|d| !d.is_empty()),
            "{} sin descripción",
            herramienta.name
        );
        assert_eq!(herramienta.input_schema["type"], "object");
    }
}

#[tokio::test]
async fn validar_rut_responde_con_fuente_y_fecha() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "validar_rut", json!({"rut": "12345678-5"})).await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["valido"], true);
    assert_eq!(datos["rut"], "12.345.678-5");
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn validar_rut_con_digito_incorrecto_da_rut_invalido() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "validar_rut", json!({"rut": "12.345.678-9"})).await;
    let datos = assert_error(&resultado, "RUT_INVALIDO");
    assert!(!datos.to_string().contains("12.345.678"));
}

#[tokio::test]
async fn obtener_indicador_entrega_valor_fuente_y_consulta() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "obtener_indicador",
        json!({"indicador": "uf", "fecha": "2026-12-01"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["valor"], "39485.65");
    assert_eq!(datos["fecha_vigencia"], "2026-12-01");
    assert_eq!(datos["fuente"], "fija");
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn obtener_indicador_rechaza_parametros_invalidos() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "obtener_indicador", json!({"indicador": "oro"})).await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
    let resultado = llamar(
        &cliente,
        "obtener_indicador",
        json!({"indicador": "uf", "fecha": "01-12-2026"}),
    )
    .await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
}

#[tokio::test]
async fn obtener_indicador_informa_fuente_no_disponible() {
    let cliente = cliente(false).await;
    let resultado = llamar(&cliente, "obtener_indicador", json!({"indicador": "dolar"})).await;
    assert_error(&resultado, "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn obtener_indicador_rechaza_fecha_futura() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "obtener_indicador",
        json!({"indicador": "dolar", "fecha": "2999-01-01"}),
    )
    .await;
    assert_error(&resultado, "FECHA_FUERA_DE_RANGO");
}

#[tokio::test]
async fn convertir_monto_acepta_numero_y_texto() {
    let cliente = cliente(true).await;
    for monto in [json!(2), json!("2")] {
        let resultado = llamar(
            &cliente,
            "convertir_monto",
            json!({"monto": monto, "de": "UF", "a": "CLP"}),
        )
        .await;
        let datos = assert_exito(&resultado);
        assert_eq!(datos["resultado"], "78971.3");
        assert!(datos["fuente"].is_string());
        assert!(datos["consultado_en"].is_string());
    }
}

#[tokio::test]
async fn convertir_monto_rechaza_monto_y_unidad_invalidos() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "convertir_monto",
        json!({"monto": "mucho", "de": "UF", "a": "CLP"}),
    )
    .await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
    let resultado = llamar(
        &cliente,
        "convertir_monto",
        json!({"monto": 1, "de": "UF", "a": "BTC"}),
    )
    .await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
}

#[tokio::test]
async fn convertir_monto_informa_fuente_no_disponible() {
    let cliente = cliente(false).await;
    let resultado = llamar(
        &cliente,
        "convertir_monto",
        json!({"monto": 1, "de": "USD", "a": "CLP"}),
    )
    .await;
    assert_error(&resultado, "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn es_feriado_reconoce_navidad() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "es_feriado", json!({"fecha": "2026-12-25"})).await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["es_feriado"], true);
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn es_feriado_fuera_de_los_anios_con_datos_da_error() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "es_feriado", json!({"fecha": "2030-01-01"})).await;
    assert_error(&resultado, "FECHA_FUERA_DE_RANGO");
    let resultado = llamar(&cliente, "es_feriado", json!({"fecha": "mañana"})).await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
}

#[tokio::test]
async fn listar_feriados_devuelve_el_anio() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "listar_feriados", json!({"anio": 2026})).await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["anio"], 2026);
    assert!(!datos["feriados"].as_array().unwrap().is_empty());
    assert!(datos["fuente"].is_string());
}

#[tokio::test]
async fn listar_feriados_de_un_anio_sin_datos_da_error() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "listar_feriados", json!({"anio": 1999})).await;
    assert_error(&resultado, "FECHA_FUERA_DE_RANGO");
}

#[tokio::test]
async fn es_dia_habil_distingue_sabado_segun_calendario() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "es_dia_habil", json!({"fecha": "2026-12-12"})).await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["es_habil"], false);
    assert_eq!(datos["motivo"], "fin_de_semana");
    let resultado = llamar(
        &cliente,
        "es_dia_habil",
        json!({"fecha": "2026-12-12", "calendario": "lunes_a_sabado"}),
    )
    .await;
    assert_eq!(assert_exito(&resultado)["es_habil"], true);
}

#[tokio::test]
async fn es_dia_habil_rechaza_calendario_desconocido() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "es_dia_habil",
        json!({"fecha": "2026-12-14", "calendario": "domingos"}),
    )
    .await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
}

#[tokio::test]
async fn sumar_dias_habiles_salta_feriados_y_fines_de_semana() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "sumar_dias_habiles",
        json!({"fecha": "2026-12-24", "dias": 1}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["fecha_resultante"], "2026-12-28");
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn sumar_dias_habiles_fuera_de_rango_da_error() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "sumar_dias_habiles",
        json!({"fecha": "2027-12-30", "dias": 5}),
    )
    .await;
    assert_error(&resultado, "FECHA_FUERA_DE_RANGO");
}

#[tokio::test]
async fn buscar_comuna_tolera_tildes_y_errores() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "buscar_comuna", json!({"texto": "TALCA"})).await;
    let datos = assert_exito(&resultado);
    assert!(
        datos["coincidencias"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["nombre"] == "Talca")
    );
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn buscar_comuna_sin_coincidencias_devuelve_lista_vacia() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "buscar_comuna", json!({"texto": "Xyzzyx"})).await;
    let datos = assert_exito(&resultado);
    assert!(datos["coincidencias"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn buscar_comuna_sin_texto_da_error() {
    let cliente = cliente(true).await;
    let respuesta = cliente
        .call_tool(CallToolRequestParams::new("buscar_comuna"))
        .await
        .unwrap();
    assert_eq!(respuesta.is_error, Some(true));
}

#[tokio::test]
async fn listar_comunas_por_region() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "listar_comunas", json!({"region": "Maule"})).await;
    let datos = assert_exito(&resultado);
    assert!(!datos["comunas"].as_array().unwrap().is_empty());
    assert!(datos["fuente"].is_string());
}

#[tokio::test]
async fn listar_comunas_de_region_desconocida_da_error() {
    let cliente = cliente(true).await;
    let resultado = llamar(&cliente, "listar_comunas", json!({"region": "Atlántida"})).await;
    assert_error(&resultado, "PARAMETRO_INVALIDO");
}

#[tokio::test]
async fn calcular_honorarios_desde_el_bruto() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_honorarios",
        json!({"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["bruto"], "800000");
    assert_eq!(datos["retencion"], "122000");
    assert_eq!(datos["liquido"], "678000");
    assert_eq!(datos["tasa"], "0.1525");
    assert_eq!(datos["desglose"]["pasos"].as_array().unwrap().len(), 3);
    assert_eq!(
        datos["desglose"]["parametros_usados"][0]["nombre"],
        "honorarios.retencion"
    );
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn calcular_honorarios_desde_el_liquido_y_con_monto_en_texto() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_honorarios",
        json!({"monto": "800000", "tipo_monto": "liquido", "fecha_emision": "2027-06-15"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["bruto"], "952381");
    assert_eq!(datos["retencion"], "152381");
    assert_eq!(datos["liquido"], "800000");
}

#[tokio::test]
async fn calcular_honorarios_con_errores() {
    let cliente = cliente(true).await;
    let sin_tasa = llamar(
        &cliente,
        "calcular_honorarios",
        json!({"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2024-12-31"}),
    )
    .await;
    assert_error(&sin_tasa, "PARAMETRO_NO_VIGENTE");
    for argumentos in [
        json!({"monto": 0, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}),
        json!({"monto": -5, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}),
        json!({"monto": "mucho", "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}),
        json!({"monto": 800000, "tipo_monto": "neto", "fecha_emision": "2026-06-15"}),
        json!({"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "15-06-2026"}),
    ] {
        let resultado = llamar(&cliente, "calcular_honorarios", argumentos).await;
        assert_error(&resultado, "PARAMETRO_INVALIDO");
    }
}

#[tokio::test]
async fn calcular_hora_extra_con_sueldo_mensual() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_hora_extra",
        json!({"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 10, "fecha": "2026-06-15"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["valor_hora_ordinaria"], "4444");
    assert_eq!(datos["valor_hora_extra"], "6667");
    assert_eq!(datos["total"], "66667");
    assert_eq!(datos["recargo"], "0.5");
    assert_eq!(datos["desglose"]["pasos"].as_array().unwrap().len(), 6);
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn calcular_hora_extra_acepta_recargo_y_horas_en_texto() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_hora_extra",
        json!({"sueldo_mensual": "800000", "jornada_semanal": "42", "horas_extra": "1", "fecha": "2026-06-15", "recargo": 0.75}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["valor_hora_extra"], "7778");
}

#[tokio::test]
async fn calcular_hora_extra_con_errores() {
    let cliente = cliente(true).await;
    let sin_jornada = llamar(
        &cliente,
        "calcular_hora_extra",
        json!({"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 1, "fecha": "2024-04-25"}),
    )
    .await;
    assert_error(&sin_jornada, "PARAMETRO_NO_VIGENTE");
    for argumentos in [
        json!({"sueldo_mensual": 800000, "jornada_semanal": 44, "horas_extra": 1, "fecha": "2026-06-15"}),
        json!({"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 1, "fecha": "2026-06-15", "recargo": 0.4}),
        json!({"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 0, "fecha": "2026-06-15"}),
        json!({"sueldo_mensual": 0, "jornada_semanal": 42, "horas_extra": 1, "fecha": "2026-06-15"}),
        json!({"sueldo_mensual": "mucho", "jornada_semanal": 42, "horas_extra": 1, "fecha": "2026-06-15"}),
        json!({"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 1, "fecha": "15-06-2026"}),
    ] {
        let resultado = llamar(&cliente, "calcular_hora_extra", argumentos).await;
        assert_error(&resultado, "PARAMETRO_INVALIDO");
    }
}

#[tokio::test]
async fn reajustar_por_ipc_entre_dos_meses() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "reajustar_por_ipc",
        json!({"monto": 500000, "mes_inicial": "2025-07", "mes_final": "2026-07"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["variacion_porcentual"], "3.5");
    assert_eq!(datos["monto_reajustado"], "517500");
    assert_eq!(datos["diferencia"], "17500");
    assert_eq!(datos["indice_inicial"], "108.62");
    assert_eq!(datos["indice_final"], "112.45");
    assert_eq!(datos["desglose"]["pasos"].as_array().unwrap().len(), 6);
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn reajustar_por_ipc_con_el_mismo_mes_da_variacion_cero() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "reajustar_por_ipc",
        json!({"monto": "500000", "mes_inicial": "2026-07", "mes_final": "2026-07"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["variacion_porcentual"], "0");
    assert_eq!(datos["monto_reajustado"], "500000");
}

#[tokio::test]
async fn reajustar_por_ipc_con_mes_sin_publicar_informa_el_ultimo() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "reajustar_por_ipc",
        json!({"monto": 500000, "mes_inicial": "2026-07", "mes_final": "2026-12"}),
    )
    .await;
    let error = assert_error(&resultado, "IPC_NO_PUBLICADO");
    assert!(error["mensaje"].as_str().unwrap().contains("2026-11"));
}

#[tokio::test]
async fn reajustar_por_ipc_con_errores() {
    let cliente = cliente(true).await;
    for argumentos in [
        json!({"monto": 500000, "mes_inicial": "2026-07", "mes_final": "2025-07"}),
        json!({"monto": 0, "mes_inicial": "2025-07", "mes_final": "2026-07"}),
        json!({"monto": 500000, "mes_inicial": "2025-13", "mes_final": "2026-07"}),
        json!({"monto": 500000, "mes_inicial": "07-2025", "mes_final": "2026-07"}),
    ] {
        let resultado = llamar(&cliente, "reajustar_por_ipc", argumentos).await;
        assert_error(&resultado, "PARAMETRO_INVALIDO");
    }
    let sin_dato = llamar(
        &cliente,
        "reajustar_por_ipc",
        json!({"monto": 500000, "mes_inicial": "1990-01", "mes_final": "2026-07"}),
    )
    .await;
    assert_error(&sin_dato, "FECHA_FUERA_DE_RANGO");
}

#[tokio::test]
async fn reajustar_por_ipc_sin_fuente_no_inventa_el_indice() {
    let cliente = cliente(false).await;
    let resultado = llamar(
        &cliente,
        "reajustar_por_ipc",
        json!({"monto": 500000, "mes_inicial": "2025-07", "mes_final": "2026-07"}),
    )
    .await;
    assert_error(&resultado, "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn calcular_gratificacion_anual_es_oficial() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_gratificacion",
        json!({"remuneraciones_anuales": 12000000, "anio": 2026}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["modalidad"], "anual");
    assert_eq!(datos["oficial"], true);
    assert_eq!(datos["tope"], "2629377");
    assert_eq!(datos["gratificacion"], "2629377");
    assert_eq!(datos["tope_aplicado"], true);
    assert_eq!(datos["fecha_ingreso_minimo"], "2026-12-31");
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn calcular_gratificacion_mensual_es_una_referencia_no_oficial() {
    let cliente = cliente(true).await;
    let sin_tope = llamar(
        &cliente,
        "calcular_gratificacion",
        json!({"remuneracion_mensual": 800000, "fecha": "2026-06-15"}),
    )
    .await;
    let datos = assert_exito(&sin_tope);
    assert_eq!(datos["modalidad"], "mensual_referencia");
    assert_eq!(datos["oficial"], false);
    assert_eq!(datos["gratificacion"], "200000");
    assert_eq!(datos["tope"], "219115");
    assert_eq!(datos["tope_aplicado"], false);
    assert!(
        datos["limitaciones"]
            .as_str()
            .unwrap()
            .contains("NO OFICIAL")
    );

    let con_tope = llamar(
        &cliente,
        "calcular_gratificacion",
        json!({"remuneracion_mensual": "1000000", "fecha": "2026-06-15"}),
    )
    .await;
    let datos = assert_exito(&con_tope);
    assert_eq!(datos["gratificacion"], "219115");
    assert_eq!(datos["tope_aplicado"], true);
}

#[tokio::test]
async fn calcular_gratificacion_con_errores() {
    let cliente = cliente(true).await;
    for argumentos in [
        json!({"remuneracion_mensual": 800000, "fecha": "2027-03-01"}),
        json!({"remuneraciones_anuales": 8000000, "anio": 2027}),
    ] {
        let resultado = llamar(&cliente, "calcular_gratificacion", argumentos).await;
        assert_error(&resultado, "PARAMETRO_NO_VIGENTE");
    }
    for argumentos in [
        json!({}),
        json!({"remuneracion_mensual": 800000}),
        json!({"remuneraciones_anuales": 8000000}),
        json!({"remuneracion_mensual": 800000, "fecha": "2026-06-15", "remuneraciones_anuales": 8000000, "anio": 2026}),
        json!({"remuneracion_mensual": 0, "fecha": "2026-06-15"}),
        json!({"remuneracion_mensual": "mucho", "fecha": "2026-06-15"}),
        json!({"remuneracion_mensual": 800000, "fecha": "15-06-2026"}),
        json!({"remuneraciones_anuales": 8000000, "anio": 999999}),
    ] {
        let resultado = llamar(&cliente, "calcular_gratificacion", argumentos).await;
        assert_error(&resultado, "PARAMETRO_INVALIDO");
    }
}

#[tokio::test]
async fn crear_recordatorio_mueve_el_feriado_y_entrega_el_ics() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "crear_recordatorio",
        json!({
            "titulo": "Pagar IVA, F29",
            "fecha": "2026-12-25",
            "dias_aviso": 3,
            "ajuste": "habil_anterior",
            "descripcion": "Línea 1\nLínea 2"
        }),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["fecha_original"], "2026-12-25");
    assert_eq!(datos["fecha_final"], "2026-12-24");
    assert_eq!(datos["motivo_del_ajuste"], "feriado");
    assert_eq!(datos["fecha_aviso"], "2026-12-21");
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
    let ics = datos["contenido_ics"].as_str().unwrap();
    assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
    assert!(ics.contains("DTSTART;VALUE=DATE:20261224\r\n"));
    assert!(ics.contains("SUMMARY:Pagar IVA\\, F29\r\n"));
    assert!(ics.contains("DESCRIPTION:Línea 1\\nLínea 2\r\n"));
    assert!(ics.contains("TRIGGER:-P2DT15H\r\n"));
}

#[tokio::test]
async fn crear_recordatorio_sin_ajuste_no_agrega_motivo() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "crear_recordatorio",
        json!({"titulo": "Renovar", "fecha": "2030-05-15", "dias_aviso": 0, "ajuste": "ninguno"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["fecha_final"], "2030-05-15");
    assert!(datos.get("motivo_del_ajuste").is_none());
}

#[tokio::test]
async fn crear_recordatorio_con_errores() {
    let cliente = cliente(true).await;
    let casos = [
        (
            json!({"titulo": "x", "fecha": "2026-12-25", "dias_aviso": 31, "ajuste": "ninguno"}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"titulo": "  ", "fecha": "2026-12-25", "dias_aviso": 1, "ajuste": "ninguno"}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"titulo": "x", "fecha": "2026-12-25", "dias_aviso": 1, "ajuste": "mañana"}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"titulo": "x", "fecha": "25-12-2026", "dias_aviso": 1, "ajuste": "ninguno"}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"titulo": "x", "fecha": "2030-05-15", "dias_aviso": 1, "ajuste": "habil_siguiente"}),
            "FECHA_FUERA_DE_RANGO",
        ),
    ];
    for (argumentos, codigo) in casos {
        let resultado = llamar(&cliente, "crear_recordatorio", argumentos.clone()).await;
        assert_error(&resultado, codigo);
    }
}

#[tokio::test]
async fn calcular_permiso_circulacion_aplica_la_escala_por_tramos() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_permiso_circulacion",
        json!({"tasacion_fiscal": 8000000, "anio": 2026}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["permiso"], "118600");
    assert_eq!(datos["minimo_aplicado"], false);
    assert_eq!(datos["utm"]["valor"], "69000");
    assert_eq!(datos["utm"]["fecha"], "2026-01-01");
    assert_eq!(datos["anio"], 2026);
    assert!(datos["desglose"]["pasos"].as_array().unwrap().len() >= 5);
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn calcular_permiso_circulacion_con_el_minimo_y_texto() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_permiso_circulacion",
        json!({"tasacion_fiscal": "1000000", "anio": 2026}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["permiso"], "34500");
    assert_eq!(datos["minimo_aplicado"], true);
}

#[tokio::test]
async fn calcular_permiso_circulacion_con_errores() {
    let cliente = cliente(true).await;
    let casos = [
        (
            json!({"tasacion_fiscal": 0, "anio": 2026}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"tasacion_fiscal": "mucho", "anio": 2026}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"tasacion_fiscal": 5000000, "anio": 1900}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"tasacion_fiscal": 5000000, "anio": 2025}),
            "PARAMETRO_NO_VIGENTE",
        ),
    ];
    for (argumentos, codigo) in casos {
        let resultado = llamar(&cliente, "calcular_permiso_circulacion", argumentos).await;
        assert_error(&resultado, codigo);
    }

    let sin_fuente = self::cliente(false).await;
    let resultado = llamar(
        &sin_fuente,
        "calcular_permiso_circulacion",
        json!({"tasacion_fiscal": 5000000, "anio": 2026}),
    )
    .await;
    assert_error(&resultado, "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn monto_en_palabras_escribe_el_monto_en_espanol_de_chile() {
    let cliente = cliente(true).await;
    let casos = [
        (
            json!({"monto": 1521000}),
            "un millón quinientos veintiún mil pesos",
        ),
        (
            json!({"monto": "21000", "moneda": "clp"}),
            "veintiún mil pesos",
        ),
        (json!({"monto": 1}), "un peso"),
        (json!({"monto": 1000000000}), "mil millones de pesos"),
        (json!({"monto": 2, "moneda": "USD"}), "dos dólares"),
    ];
    for (argumentos, esperado) in casos {
        let resultado = llamar(&cliente, "monto_en_palabras", argumentos).await;
        let datos = assert_exito(&resultado);
        assert_eq!(datos["texto"], esperado);
        assert!(datos["fuente"].is_string());
        assert!(datos["consultado_en"].is_string());
    }
}

#[tokio::test]
async fn monto_en_palabras_con_errores() {
    let cliente = cliente(true).await;
    let casos = [
        json!({"monto": 0}),
        json!({"monto": -3}),
        json!({"monto": 1000000000000_u64}),
        json!({"monto": "10.5"}),
        json!({"monto": "mucho"}),
        json!({"monto": 10, "moneda": "UF"}),
    ];
    for argumentos in casos {
        let resultado = llamar(&cliente, "monto_en_palabras", argumentos).await;
        assert_error(&resultado, "PARAMETRO_INVALIDO");
    }
}

#[tokio::test]
async fn consultar_mes_revision_entrega_el_mes_y_el_proximo_turno() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "consultar_mes_revision",
        json!({"ultimo_digito": 9, "fecha": "2026-12-24"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["mes"], 1);
    assert_eq!(datos["nombre_mes"], "enero");
    assert_eq!(datos["en_el_mes_asignado"], false);
    assert_eq!(datos["proximo_turno_desde"], "2027-01-01");
    assert_eq!(datos["proximo_turno_hasta"], "2027-01-31");
    assert!(
        datos["aviso"]
            .as_str()
            .is_some_and(|aviso| aviso.contains("vencimiento del certificado"))
    );
    assert!(datos["fuente"].is_string());
    assert!(datos["consultado_en"].is_string());
}

#[tokio::test]
async fn consultar_mes_revision_acepta_el_digito_como_texto_y_fecha_por_defecto() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "consultar_mes_revision",
        json!({"ultimo_digito": "0"}),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["nombre_mes"], "febrero");
    assert!(datos["proximo_turno_desde"].is_string());
}

#[tokio::test]
async fn consultar_mes_revision_con_errores() {
    let cliente = cliente(true).await;
    let casos = [
        json!({"ultimo_digito": 10}),
        json!({"ultimo_digito": "ab"}),
        json!({"ultimo_digito": "-1"}),
        json!({"ultimo_digito": 5, "fecha": "24-12-2026"}),
    ];
    for argumentos in casos {
        let resultado = llamar(&cliente, "consultar_mes_revision", argumentos).await;
        assert_error(&resultado, "PARAMETRO_INVALIDO");
    }
}

#[tokio::test]
async fn calcular_feriado_proporcional_cuenta_festivos_y_fraccion() {
    let cliente = cliente(true).await;
    let resultado = llamar(
        &cliente,
        "calcular_feriado_proporcional",
        json!({
            "fecha_termino": "2026-12-23",
            "meses": 0,
            "dias": 0,
            "feriado_pendiente": 3,
            "remuneracion_diaria": 30000
        }),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["dias_habiles"], "3");
    assert_eq!(datos["dias_inhabiles"], 3);
    assert_eq!(datos["dias_a_indemnizar"], "6");
    assert_eq!(datos["monto"], "180000");
    assert_eq!(datos["experimental"], true);
    assert!(datos["desglose"]["pasos"].is_array());
    assert!(datos["fuente"].is_string());

    let resultado = llamar(
        &cliente,
        "calcular_feriado_proporcional",
        json!({
            "fecha_termino": "2026-12-01",
            "meses": 3,
            "dias": 0,
            "remuneracion_diaria": "30000"
        }),
    )
    .await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["dias_habiles"], "3.75");
    assert_eq!(datos["dias_a_indemnizar"], "5.75");
    assert_eq!(datos["monto"], "172500");
}

#[tokio::test]
async fn calcular_feriado_proporcional_con_errores() {
    let cliente = cliente(true).await;
    let casos = [
        (
            json!({"fecha_termino": "2026-12-23", "meses": 12, "dias": 0, "remuneracion_diaria": 30000}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"fecha_termino": "2026-12-23", "meses": 1, "dias": 0, "remuneracion_diaria": 0}),
            "PARAMETRO_INVALIDO",
        ),
        (
            json!({"fecha_termino": "2030-05-15", "meses": 1, "dias": 0, "remuneracion_diaria": 30000}),
            "FECHA_FUERA_DE_RANGO",
        ),
    ];
    for (argumentos, codigo) in casos {
        let resultado = llamar(&cliente, "calcular_feriado_proporcional", argumentos).await;
        assert_error(&resultado, codigo);
    }
}

fn finiquito_base() -> Value {
    json!({
        "fecha_inicio": "2025-03-01",
        "fecha_termino": "2026-12-23",
        "fecha_pago": "2026-12-24",
        "base_indemnizatoria": 1000000,
        "aviso_30_dias": false,
        "causal": "necesidades_de_la_empresa",
        "tipo_contrato": "indefinido",
        "trabajadora_casa_particular": false,
        "indemnizacion_pactada": false
    })
}

#[tokio::test]
async fn calcular_finiquito_muestra_cada_componente() {
    let cliente = cliente(true).await;
    let mut argumentos = finiquito_base();
    argumentos["feriado"] = json!({
        "meses": 0,
        "dias": 0,
        "feriado_pendiente": 3,
        "remuneracion_diaria": 30000
    });
    argumentos["remuneraciones_pendientes"] = json!(250000);
    let resultado = llamar(&cliente, "calcular_finiquito", argumentos).await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["anios_completos"], 1);
    assert_eq!(datos["fraccion_superior_a_seis_meses"], true);
    assert_eq!(datos["dias_indemnizacion"], "60");
    assert_eq!(datos["indemnizacion_anios_servicio"], "2000000");
    assert_eq!(datos["indemnizacion_aviso_previo"], "1000000");
    assert_eq!(datos["feriado"]["monto"], "180000");
    assert_eq!(datos["remuneraciones_pendientes"], "250000");
    assert_eq!(datos["total"], "3430000");
    assert_eq!(datos["tope_base_aplicado"], false);
    assert_eq!(datos["uf"]["fecha"], "2026-11-30");
    assert_eq!(datos["experimental"], true);
    assert!(datos["desglose"]["pasos"].is_array());
}

#[tokio::test]
async fn calcular_finiquito_limita_la_base_a_90_uf() {
    let cliente = cliente(true).await;
    let mut argumentos = finiquito_base();
    argumentos["base_indemnizatoria"] = json!(5000000);
    argumentos["aviso_30_dias"] = json!(true);
    let resultado = llamar(&cliente, "calcular_finiquito", argumentos).await;
    let datos = assert_exito(&resultado);
    assert_eq!(datos["tope_base_aplicado"], true);
    assert_eq!(datos["tope_base"], "3553708.50");
    assert_eq!(datos["base_usada"], "3553708.50");
    assert_eq!(datos["indemnizacion_anios_servicio"], "7107417");
    assert_eq!(datos["indemnizacion_aviso_previo"], "0");
    assert!(datos.get("feriado").is_none());
}

#[tokio::test]
async fn calcular_finiquito_con_errores() {
    let cliente = cliente(true).await;
    let con = |campo: &str, valor: Value| {
        let mut argumentos = finiquito_base();
        argumentos[campo] = valor;
        argumentos
    };
    let casos = [
        (con("causal", json!("renuncia")), "PARAMETRO_INVALIDO"),
        (
            con("tipo_contrato", json!("obra_o_faena")),
            "PARAMETRO_INVALIDO",
        ),
        (
            con("trabajadora_casa_particular", json!(true)),
            "PARAMETRO_INVALIDO",
        ),
        (
            con("indemnizacion_pactada", json!(true)),
            "PARAMETRO_INVALIDO",
        ),
        (
            con("fecha_inicio", json!("1981-08-13")),
            "PARAMETRO_INVALIDO",
        ),
        (con("fecha_pago", json!("2026-12-01")), "PARAMETRO_INVALIDO"),
        (
            con("base_indemnizatoria", json!("1000.5")),
            "PARAMETRO_INVALIDO",
        ),
    ];
    for (argumentos, codigo) in casos {
        let resultado = llamar(&cliente, "calcular_finiquito", argumentos).await;
        assert_error(&resultado, codigo);
    }
    let mut lejano = finiquito_base();
    lejano["fecha_termino"] = json!("2030-05-15");
    lejano["fecha_pago"] = json!("2030-05-15");
    lejano["feriado"] = json!({"meses": 1, "dias": 0, "remuneracion_diaria": 30000});
    let resultado = llamar(&cliente, "calcular_finiquito", lejano).await;
    assert_error(&resultado, "FECHA_FUERA_DE_RANGO");

    let sin_fuente = self::cliente(false).await;
    let resultado = llamar(&sin_fuente, "calcular_finiquito", finiquito_base()).await;
    assert_error(&resultado, "FUENTE_NO_DISPONIBLE");
}
