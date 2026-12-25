use std::sync::Arc;

use chile_core::consultas::Consultas;
use chile_core::indicadores::{ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Observacion};
use chile_rest::{documento_openapi, router_rest};
use chrono::{DateTime, Datelike, NaiveDate};
use reqwest::StatusCode;
use rust_decimal::Decimal;
use serde_json::Value;
use tokio::net::TcpListener;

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
        if indicador == Indicador::IpcIndice {
            return indice_ipc(fecha.unwrap_or(hoy));
        }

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

async fn levantar(disponible: bool) -> String {
    let escucha = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", escucha.local_addr().unwrap());
    let router = router_rest(Arc::new(Consultas::nuevas(FuenteFija { disponible })));
    tokio::spawn(async move { axum::serve(escucha, router).await });

    base
}

async fn pedir(base: &str, ruta: &str) -> (StatusCode, Value) {
    let respuesta = reqwest::get(format!("{base}{ruta}")).await.unwrap();
    let estado = respuesta.status();
    let texto = respuesta.text().await.unwrap();

    (estado, serde_json::from_str(&texto).unwrap())
}

async fn enviar(base: &str, ruta: &str, cuerpo: &str) -> (StatusCode, Value) {
    let respuesta = reqwest::Client::new()
        .post(format!("{base}{ruta}"))
        .header("content-type", "application/json")
        .body(cuerpo.to_string())
        .send()
        .await
        .unwrap();
    let estado = respuesta.status();
    let texto = respuesta.text().await.unwrap();

    (estado, serde_json::from_str(&texto).unwrap())
}

fn por_ruta<'a>(valor: &'a Value, ruta: &str) -> &'a Value {
    ruta.split('.').fold(valor, |actual, parte| &actual[parte])
}

fn consulta_de(entrada: &Value) -> String {
    let pares: Vec<String> = entrada
        .as_object()
        .unwrap()
        .iter()
        .map(|(clave, valor)| match valor {
            Value::String(texto) => format!("{clave}={texto}"),
            otro => format!("{clave}={otro}"),
        })
        .collect();

    pares.join("&")
}

#[tokio::test]
async fn la_bateria_compartida_da_los_mismos_resultados() {
    let bateria: Value = serde_json::from_str(include_str!("../../../pruebas/casos.json")).unwrap();
    let base = levantar(true).await;
    for caso in bateria["casos"].as_array().unwrap() {
        let nombre = caso["nombre"].as_str().unwrap();
        let entrada = &caso["entrada"];
        let (estado, cuerpo) = match caso["herramienta"].as_str().unwrap() {
            "validar_rut" => {
                pedir(&base, &format!("/v1/rut/validar?{}", consulta_de(entrada))).await
            }
            "es_dia_habil" => {
                pedir(
                    &base,
                    &format!("/v1/dias-habiles/consultar?{}", consulta_de(entrada)),
                )
                .await
            }
            "sumar_dias_habiles" => {
                pedir(
                    &base,
                    &format!("/v1/dias-habiles/sumar?{}", consulta_de(entrada)),
                )
                .await
            }
            "calcular_honorarios" => {
                enviar(&base, "/v1/honorarios/calcular", &entrada.to_string()).await
            }
            "calcular_hora_extra" => {
                enviar(&base, "/v1/horas-extra/calcular", &entrada.to_string()).await
            }
            "reajustar_por_ipc" => enviar(&base, "/v1/ipc/reajustar", &entrada.to_string()).await,
            "calcular_gratificacion" => {
                enviar(&base, "/v1/gratificacion/calcular", &entrada.to_string()).await
            }
            otra => panic!("herramienta desconocida en la batería: {otra}"),
        };
        if let Some(codigo) = caso["error"].as_str() {
            assert!(!estado.is_success(), "{nombre}: {cuerpo}");
            assert_eq!(cuerpo["codigo"], codigo, "{nombre}");
            assert!(cuerpo["mensaje"].is_string(), "{nombre}");
        } else {
            assert_eq!(estado, StatusCode::OK, "{nombre}: {cuerpo}");
            for (ruta, esperado) in caso["esperado"].as_object().unwrap() {
                assert_eq!(por_ruta(&cuerpo, ruta), esperado, "{nombre}: {ruta}");
            }
        }
    }
}

async fn assert_exito(base: &str, ruta: &str) -> Value {
    let (estado, cuerpo) = pedir(base, ruta).await;
    assert_eq!(estado, StatusCode::OK, "{ruta}: {cuerpo}");
    assert!(cuerpo["fuente"].is_string(), "{ruta} sin fuente");
    assert!(cuerpo["consultado_en"].is_string(), "{ruta} sin fecha");
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_")),
        "{ruta} sin check_id"
    );
    assert!(
        cuerpo["limitaciones"]
            .as_str()
            .is_some_and(|texto| !texto.is_empty()),
        "{ruta} sin limitaciones"
    );
    cuerpo
}

async fn assert_error(base: &str, ruta: &str, estado: StatusCode, codigo: &str) {
    let (recibido, cuerpo) = pedir(base, ruta).await;
    assert_eq!(recibido, estado, "{ruta}: {cuerpo}");
    assert_eq!(cuerpo["codigo"], codigo, "{ruta}");
    assert!(cuerpo["mensaje"].is_string(), "{ruta}");
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_")),
        "{ruta} sin check_id"
    );
}

#[tokio::test]
async fn validar_rut() {
    let base = levantar(true).await;
    let cuerpo = assert_exito(&base, "/v1/rut/validar?rut=12345678-5").await;
    assert_eq!(cuerpo["rut"], "12.345.678-5");
    assert_error(
        &base,
        "/v1/rut/validar?rut=12345678-9",
        StatusCode::BAD_REQUEST,
        "RUT_INVALIDO",
    )
    .await;
    assert_error(
        &base,
        "/v1/rut/validar",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
}

#[tokio::test]
async fn obtener_indicador() {
    let base = levantar(true).await;
    let cuerpo = assert_exito(&base, "/v1/indicadores/uf?fecha=2026-12-01").await;
    assert_eq!(cuerpo["valor"], "900");
    assert_eq!(cuerpo["fecha_vigencia"], "2026-12-01");
    assert_error(
        &base,
        "/v1/indicadores/oro",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
    assert_error(
        &base,
        "/v1/indicadores/dolar?fecha=2999-01-01",
        StatusCode::NOT_FOUND,
        "FECHA_FUERA_DE_RANGO",
    )
    .await;
}

#[tokio::test]
async fn sin_fuente_responde_503() {
    let base = levantar(false).await;
    for ruta in [
        "/v1/indicadores/uf",
        "/v1/conversiones?monto=1&de=USD&a=CLP",
    ] {
        assert_error(
            &base,
            ruta,
            StatusCode::SERVICE_UNAVAILABLE,
            "FUENTE_NO_DISPONIBLE",
        )
        .await;
    }
}

#[tokio::test]
async fn convertir_monto() {
    let base = levantar(true).await;
    let cuerpo = assert_exito(&base, "/v1/conversiones?monto=2&de=USD&a=CLP").await;
    assert_eq!(cuerpo["resultado"], "1800");
    assert_error(
        &base,
        "/v1/conversiones?monto=mucho&de=USD&a=CLP",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
}

#[tokio::test]
async fn feriados() {
    let base = levantar(true).await;
    let cuerpo = assert_exito(&base, "/v1/feriados/consultar?fecha=2026-12-25").await;
    assert_eq!(cuerpo["es_feriado"], true);
    let cuerpo = assert_exito(&base, "/v1/feriados/2026").await;
    assert_eq!(cuerpo["anio"], 2026);
    assert_error(
        &base,
        "/v1/feriados/consultar?fecha=ayer",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
    assert_error(
        &base,
        "/v1/feriados/1999",
        StatusCode::NOT_FOUND,
        "FECHA_FUERA_DE_RANGO",
    )
    .await;
    assert_error(
        &base,
        "/v1/feriados/abc",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
}

#[tokio::test]
async fn dias_habiles() {
    let base = levantar(true).await;
    let cuerpo = assert_exito(&base, "/v1/dias-habiles/consultar?fecha=2026-12-12").await;
    assert_eq!(cuerpo["es_habil"], false);
    let cuerpo = assert_exito(&base, "/v1/dias-habiles/sumar?fecha=2026-12-24&dias=1").await;
    assert_eq!(cuerpo["fecha_resultante"], "2026-12-28");
    assert_error(
        &base,
        "/v1/dias-habiles/consultar?fecha=2026-12-14&calendario=domingos",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
    assert_error(
        &base,
        "/v1/dias-habiles/sumar?fecha=2026-12-24&dias=uno",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
}

#[tokio::test]
async fn comunas() {
    let base = levantar(true).await;
    let cuerpo = assert_exito(&base, "/v1/comunas/buscar?texto=talca").await;
    assert!(!cuerpo["coincidencias"].as_array().unwrap().is_empty());
    let cuerpo = assert_exito(&base, "/v1/comunas?region=Maule").await;
    assert!(!cuerpo["comunas"].as_array().unwrap().is_empty());
    assert_error(
        &base,
        "/v1/comunas/buscar",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
    assert_error(
        &base,
        "/v1/comunas?region=Atlantida",
        StatusCode::BAD_REQUEST,
        "PARAMETRO_INVALIDO",
    )
    .await;
}

#[tokio::test]
async fn calcular_honorarios_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/honorarios/calcular",
        r#"{"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["retencion"], "122000");
    assert_eq!(cuerpo["liquido"], "678000");
    assert_eq!(cuerpo["tasa"], "0.1525");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());
    assert_eq!(cuerpo["desglose"]["pasos"].as_array().unwrap().len(), 3);

    let (estado, cuerpo) = enviar(
        &base,
        "/v1/honorarios/calcular",
        r#"{"monto": "800000", "tipo_monto": "liquido", "fecha_emision": "2027-06-15"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["bruto"], "952381");
}

#[tokio::test]
async fn calcular_honorarios_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2024-12-31"}"#,
            StatusCode::NOT_FOUND,
            "PARAMETRO_NO_VIGENTE",
        ),
        (
            r#"{"monto": 0, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"monto": 800000, "tipo_monto": "neto", "fecha_emision": "2026-06-15"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"monto": 800000}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        ("no es json", StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/honorarios/calcular", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
        assert!(
            respuesta["check_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("chk_"))
        );
        assert!(!respuesta["mensaje"].as_str().unwrap().contains("800000"));
    }
}

#[tokio::test]
async fn calcular_hora_extra_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/horas-extra/calcular",
        r#"{"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 10, "fecha": "2026-06-15"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["valor_hora_ordinaria"], "4444");
    assert_eq!(cuerpo["valor_hora_extra"], "6667");
    assert_eq!(cuerpo["total"], "66667");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());
    assert_eq!(cuerpo["desglose"]["pasos"].as_array().unwrap().len(), 6);
}

#[tokio::test]
async fn calcular_hora_extra_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 1, "fecha": "2024-04-25"}"#,
            StatusCode::NOT_FOUND,
            "PARAMETRO_NO_VIGENTE",
        ),
        (
            r#"{"sueldo_mensual": 800000, "jornada_semanal": 44, "horas_extra": 1, "fecha": "2026-06-15"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"sueldo_mensual": 800000, "jornada_semanal": 42, "horas_extra": 1, "fecha": "2026-06-15", "recargo": 0.4}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"sueldo_mensual": 800000}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        ("no es json", StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/horas-extra/calcular", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
        assert!(
            respuesta["check_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("chk_"))
        );
        assert!(!respuesta["mensaje"].as_str().unwrap().contains("800000"));
    }
}

#[tokio::test]
async fn reajustar_por_ipc_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/ipc/reajustar",
        r#"{"monto": 500000, "mes_inicial": "2025-07", "mes_final": "2026-07"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["variacion_porcentual"], "3.5");
    assert_eq!(cuerpo["monto_reajustado"], "517500");
    assert_eq!(cuerpo["indice_final"], "112.45");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());
}

#[tokio::test]
async fn reajustar_por_ipc_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"monto": 500000, "mes_inicial": "2026-07", "mes_final": "2026-12"}"#,
            StatusCode::NOT_FOUND,
            "IPC_NO_PUBLICADO",
        ),
        (
            r#"{"monto": 500000, "mes_inicial": "1990-01", "mes_final": "2026-07"}"#,
            StatusCode::NOT_FOUND,
            "FECHA_FUERA_DE_RANGO",
        ),
        (
            r#"{"monto": 500000, "mes_inicial": "2026-07", "mes_final": "2025-07"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"monto": 500000, "mes_inicial": "julio", "mes_final": "2026-07"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"monto": 500000}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/ipc/reajustar", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
    }
    let sin_fuente = levantar(false).await;
    let (estado, respuesta) = enviar(
        &sin_fuente,
        "/v1/ipc/reajustar",
        r#"{"monto": 500000, "mes_inicial": "2025-07", "mes_final": "2026-07"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(respuesta["codigo"], "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn calcular_gratificacion_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/gratificacion/calcular",
        r#"{"remuneraciones_anuales": 12000000, "anio": 2026}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["modalidad"], "anual");
    assert_eq!(cuerpo["oficial"], true);
    assert_eq!(cuerpo["gratificacion"], "2629377");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );

    let (estado, cuerpo) = enviar(
        &base,
        "/v1/gratificacion/calcular",
        r#"{"remuneracion_mensual": 1000000, "fecha": "2026-06-15"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["modalidad"], "mensual_referencia");
    assert_eq!(cuerpo["oficial"], false);
    assert_eq!(cuerpo["gratificacion"], "219115");
    assert_eq!(cuerpo["tope_aplicado"], true);
}

#[tokio::test]
async fn calcular_gratificacion_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"remuneracion_mensual": 800000, "fecha": "2027-03-01"}"#,
            StatusCode::NOT_FOUND,
            "PARAMETRO_NO_VIGENTE",
        ),
        (
            r#"{"remuneraciones_anuales": 8000000, "anio": 2027}"#,
            StatusCode::NOT_FOUND,
            "PARAMETRO_NO_VIGENTE",
        ),
        (r#"{}"#, StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
        (
            r#"{"remuneracion_mensual": 0, "fecha": "2026-06-15"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        ("no es json", StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/gratificacion/calcular", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
    }
}

#[tokio::test]
async fn calcular_honorarios_no_acepta_get_ni_parametros_en_la_url() {
    let base = levantar(true).await;
    let respuesta = reqwest::get(format!(
        "{base}/v1/honorarios/calcular?monto=800000&tipo_monto=bruto&fecha_emision=2026-06-15"
    ))
    .await
    .unwrap();
    assert_eq!(respuesta.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn las_metricas_cuentan_por_herramienta_y_por_fuente() {
    let base = levantar(true).await;
    assert_exito(&base, "/v1/indicadores/uf").await;
    pedir(&base, "/v1/rut/validar?rut=1-1").await;

    let texto = reqwest::get(format!("{base}/metrics"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(texto.contains(r#"herramienta="obtener_indicador",resultado="ok"} 1"#));
    assert!(texto.contains(r#"herramienta="validar_rut",resultado="RUT_INVALIDO"} 1"#));
    assert!(texto.contains(r#"fuente="banco_central",resultado="en_vivo"} 1"#));
}

#[test]
fn el_documento_openapi_describe_todas_las_rutas() {
    let documento = serde_json::to_value(documento_openapi()).unwrap();
    for ruta in [
        "/v1/rut/validar",
        "/v1/indicadores/{codigo}",
        "/v1/conversiones",
        "/v1/feriados/consultar",
        "/v1/feriados/{anio}",
        "/v1/dias-habiles/consultar",
        "/v1/dias-habiles/sumar",
        "/v1/comunas/buscar",
        "/v1/comunas",
        "/v1/revision-tecnica/mes",
        "/metrics",
        "/health",
    ] {
        assert!(documento["paths"][ruta]["get"].is_object(), "falta {ruta}");
    }
    for ruta in [
        "/v1/honorarios/calcular",
        "/v1/horas-extra/calcular",
        "/v1/ipc/reajustar",
        "/v1/gratificacion/calcular",
        "/v1/permiso-circulacion/calcular",
        "/v1/montos/en-palabras",
    ] {
        assert!(
            documento["paths"][ruta]["post"]["requestBody"].is_object(),
            "falta {ruta}"
        );
    }
    assert_eq!(
        documento["components"]["securitySchemes"]["token"]["scheme"],
        "bearer"
    );
    let esquemas = documento["components"]["schemas"].to_string();
    assert!(esquemas.contains("check_id") && esquemas.contains("limitaciones"));
}

#[tokio::test]
async fn crear_recordatorio_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/recordatorios/crear",
        r#"{"titulo": "Pagar IVA", "fecha": "2026-12-25", "dias_aviso": 3, "ajuste": "habil_siguiente"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["fecha_original"], "2026-12-25");
    assert_eq!(cuerpo["fecha_final"], "2026-12-28");
    assert_eq!(cuerpo["motivo_del_ajuste"], "feriado");
    assert_eq!(cuerpo["fecha_aviso"], "2026-12-25");
    assert!(
        cuerpo["contenido_ics"]
            .as_str()
            .is_some_and(|ics| ics.contains("DTSTART;VALUE=DATE:20261228\r\n"))
    );
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());
}

#[tokio::test]
async fn crear_recordatorio_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"titulo": "Secreto", "fecha": "2026-12-25", "dias_aviso": 31, "ajuste": "ninguno"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"titulo": "Secreto", "fecha": "2026-12-25", "dias_aviso": 1, "ajuste": "mañana"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"titulo": "Secreto", "fecha": "2030-05-15", "dias_aviso": 1, "ajuste": "habil_anterior"}"#,
            StatusCode::NOT_FOUND,
            "FECHA_FUERA_DE_RANGO",
        ),
        (
            r#"{"titulo": "Secreto"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        ("no es json", StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/recordatorios/crear", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
        assert!(
            respuesta["check_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("chk_"))
        );
        assert!(!respuesta["mensaje"].as_str().unwrap().contains("Secreto"));
    }
}

#[tokio::test]
async fn calcular_permiso_circulacion_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/permiso-circulacion/calcular",
        r#"{"tasacion_fiscal": 100000, "anio": 2026}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["permiso"], "1460");
    assert_eq!(cuerpo["minimo_aplicado"], false);
    assert_eq!(cuerpo["utm"]["valor"], "900");
    assert_eq!(cuerpo["utm"]["fecha"], "2026-01-01");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());

    let (estado, cuerpo) = enviar(
        &base,
        "/v1/permiso-circulacion/calcular",
        r#"{"tasacion_fiscal": "10000", "anio": 2026}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["permiso"], "450");
    assert_eq!(cuerpo["minimo_aplicado"], true);
}

#[tokio::test]
async fn calcular_permiso_circulacion_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"tasacion_fiscal": 0, "anio": 2026}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"tasacion_fiscal": 100000}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"tasacion_fiscal": 100000, "anio": 1900}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"tasacion_fiscal": 100000, "anio": 2025}"#,
            StatusCode::NOT_FOUND,
            "PARAMETRO_NO_VIGENTE",
        ),
        ("no es json", StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/permiso-circulacion/calcular", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
        assert!(
            respuesta["check_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("chk_"))
        );
    }

    let sin_fuente = levantar(false).await;
    let (recibido, respuesta) = enviar(
        &sin_fuente,
        "/v1/permiso-circulacion/calcular",
        r#"{"tasacion_fiscal": 100000, "anio": 2026}"#,
    )
    .await;
    assert_eq!(recibido, StatusCode::SERVICE_UNAVAILABLE, "{respuesta}");
    assert_eq!(respuesta["codigo"], "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn monto_en_palabras_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(&base, "/v1/montos/en-palabras", r#"{"monto": 1521000}"#).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["texto"], "un millón quinientos veintiún mil pesos");
    assert_eq!(cuerpo["moneda"], "CLP");
    assert_eq!(cuerpo["monto"], "1521000");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());

    let (estado, cuerpo) = enviar(
        &base,
        "/v1/montos/en-palabras",
        r#"{"monto": "1", "moneda": "eur"}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["texto"], "un euro");
}

#[tokio::test]
async fn monto_en_palabras_con_errores() {
    let base = levantar(true).await;
    let casos = [
        r#"{"monto": 0}"#,
        r#"{"monto": 2.5}"#,
        r#"{"monto": 1000000000000}"#,
        r#"{"monto": 10, "moneda": "UF"}"#,
        r#"{"moneda": "CLP"}"#,
        "no es json",
    ];
    for cuerpo in casos {
        let (estado, respuesta) = enviar(&base, "/v1/montos/en-palabras", cuerpo).await;
        assert_eq!(estado, StatusCode::BAD_REQUEST, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], "PARAMETRO_INVALIDO", "{cuerpo}");
        assert!(
            respuesta["check_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("chk_"))
        );
    }
}

#[tokio::test]
async fn consultar_mes_revision_por_get() {
    let base = levantar(true).await;
    let (estado, cuerpo) = pedir(
        &base,
        "/v1/revision-tecnica/mes?ultimo_digito=4&fecha=2026-04-10",
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["nombre_mes"], "julio");
    assert_eq!(cuerpo["en_el_mes_asignado"], false);
    assert_eq!(cuerpo["proximo_turno_desde"], "2026-07-01");
    assert_eq!(cuerpo["proximo_turno_hasta"], "2026-07-31");
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());

    let (estado, cuerpo) = pedir(&base, "/v1/revision-tecnica/mes?ultimo_digito=2").await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["nombre_mes"], "mayo");
}

#[tokio::test]
async fn consultar_mes_revision_con_errores() {
    let base = levantar(true).await;
    for ruta in [
        "/v1/revision-tecnica/mes?ultimo_digito=12",
        "/v1/revision-tecnica/mes?ultimo_digito=x",
        "/v1/revision-tecnica/mes?ultimo_digito=3&fecha=ayer",
        "/v1/revision-tecnica/mes",
    ] {
        let (estado, cuerpo) = pedir(&base, ruta).await;
        assert_eq!(estado, StatusCode::BAD_REQUEST, "{ruta}: {cuerpo}");
        assert_eq!(cuerpo["codigo"], "PARAMETRO_INVALIDO", "{ruta}");
    }
}

#[tokio::test]
async fn calcular_feriado_proporcional_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(
        &base,
        "/v1/feriado-proporcional/calcular",
        r#"{"fecha_termino": "2026-12-01", "meses": 3, "dias": 0, "remuneracion_diaria": 30000}"#,
    )
    .await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["dias_habiles"], "3.75");
    assert_eq!(cuerpo["dias_inhabiles"], 2);
    assert_eq!(cuerpo["dias_a_indemnizar"], "5.75");
    assert_eq!(cuerpo["monto"], "172500");
    assert_eq!(cuerpo["experimental"], true);
    assert!(cuerpo["desglose"]["pasos"].is_array());
    assert!(cuerpo["fuente"].is_string());
    assert!(cuerpo["consultado_en"].is_string());
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());
}

#[tokio::test]
async fn calcular_feriado_proporcional_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            r#"{"fecha_termino": "2026-12-01", "meses": 12, "dias": 0, "remuneracion_diaria": 98765}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        (
            r#"{"fecha_termino": "2030-05-15", "meses": 1, "dias": 0, "remuneracion_diaria": 98765}"#,
            StatusCode::NOT_FOUND,
            "FECHA_FUERA_DE_RANGO",
        ),
        (
            r#"{"fecha_termino": "2026-12-01"}"#,
            StatusCode::BAD_REQUEST,
            "PARAMETRO_INVALIDO",
        ),
        ("no es json", StatusCode::BAD_REQUEST, "PARAMETRO_INVALIDO"),
    ];
    for (cuerpo, estado, codigo) in casos {
        let (recibido, respuesta) =
            enviar(&base, "/v1/feriado-proporcional/calcular", cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], codigo, "{cuerpo}");
        assert!(!respuesta["mensaje"].as_str().unwrap().contains("98765"));
    }
}

const FINIQUITO: &str = r#"{
    "fecha_inicio": "2025-03-01",
    "fecha_termino": "2026-12-23",
    "fecha_pago": "2026-12-24",
    "base_indemnizatoria": 1000000,
    "aviso_30_dias": false,
    "causal": "necesidades_de_la_empresa",
    "tipo_contrato": "indefinido",
    "trabajadora_casa_particular": false,
    "indemnizacion_pactada": false,
    "feriado": {"meses": 0, "dias": 0, "feriado_pendiente": 3, "remuneracion_diaria": 30000},
    "remuneraciones_pendientes": 250000
}"#;

#[tokio::test]
async fn calcular_finiquito_por_post() {
    let base = levantar(true).await;
    let (estado, cuerpo) = enviar(&base, "/v1/finiquito/calcular", FINIQUITO).await;
    assert_eq!(estado, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["tope_base"], "81000");
    assert_eq!(cuerpo["tope_base_aplicado"], true);
    assert_eq!(cuerpo["base_usada"], "81000");
    assert_eq!(cuerpo["indemnizacion_anios_servicio"], "162000");
    assert_eq!(cuerpo["indemnizacion_aviso_previo"], "81000");
    assert_eq!(cuerpo["feriado"]["monto"], "180000");
    assert_eq!(cuerpo["remuneraciones_pendientes"], "250000");
    assert_eq!(cuerpo["total"], "673000");
    assert_eq!(cuerpo["uf"]["fecha"], "2026-11-30");
    assert_eq!(cuerpo["experimental"], true);
    assert!(
        cuerpo["check_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("chk_"))
    );
    assert!(cuerpo["limitaciones"].is_string());
}

#[tokio::test]
async fn calcular_finiquito_con_errores() {
    let base = levantar(true).await;
    let casos = [
        (
            FINIQUITO.replace("necesidades_de_la_empresa", "renuncia"),
            StatusCode::BAD_REQUEST,
        ),
        (
            FINIQUITO.replace(r#""indefinido""#, r#""obra_o_faena""#),
            StatusCode::BAD_REQUEST,
        ),
        (
            FINIQUITO.replace(
                r#""trabajadora_casa_particular": false"#,
                r#""trabajadora_casa_particular": true"#,
            ),
            StatusCode::BAD_REQUEST,
        ),
        (
            FINIQUITO.replace("2025-03-01", "1981-08-13"),
            StatusCode::BAD_REQUEST,
        ),
        (
            FINIQUITO.replace(
                "\"base_indemnizatoria\": 1000000",
                "\"base_indemnizatoria\": 987654.5",
            ),
            StatusCode::BAD_REQUEST,
        ),
        (
            r#"{"fecha_inicio": "2025-03-01"}"#.to_string(),
            StatusCode::BAD_REQUEST,
        ),
        ("no es json".to_string(), StatusCode::BAD_REQUEST),
    ];
    for (cuerpo, estado) in casos {
        let (recibido, respuesta) = enviar(&base, "/v1/finiquito/calcular", &cuerpo).await;
        assert_eq!(recibido, estado, "{cuerpo}: {respuesta}");
        assert_eq!(respuesta["codigo"], "PARAMETRO_INVALIDO", "{cuerpo}");
        assert!(!respuesta["mensaje"].as_str().unwrap().contains("987654"));
    }
    let lejano = FINIQUITO
        .replace("2026-12-23", "2030-05-15")
        .replace("2026-12-24", "2030-05-15");
    let (recibido, respuesta) = enviar(&base, "/v1/finiquito/calcular", &lejano).await;
    assert_eq!(recibido, StatusCode::NOT_FOUND, "{respuesta}");
    assert_eq!(respuesta["codigo"], "FECHA_FUERA_DE_RANGO");

    let sin_fuente = levantar(false).await;
    let (recibido, respuesta) = enviar(&sin_fuente, "/v1/finiquito/calcular", FINIQUITO).await;
    assert_eq!(recibido, StatusCode::SERVICE_UNAVAILABLE, "{respuesta}");
    assert_eq!(respuesta["codigo"], "FUENTE_NO_DISPONIBLE");
}
