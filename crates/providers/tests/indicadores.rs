use std::time::Duration;

use chile_core::indicadores::{FuenteIndicadores, Indicador, ValorIndicador, obtener_indicador};
use chile_providers::{BancoCentral, ConCache, ConfiguracionBde, Respaldo};
use chrono::{DateTime, NaiveDate, Utc};
use wiremock::matchers::{method, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "token-de-prueba";
const FUENTE: &str = "Banco Central de Chile (API BDE)";

fn configuracion(url: String) -> ConfiguracionBde {
    ConfiguracionBde {
        url,
        token: Some(TOKEN.to_string()),
        tiempo_limite: Duration::from_millis(300),
        reintentos: 2,
        espera: Duration::from_millis(10),
    }
}

fn fuente_con(configuracion: ConfiguracionBde) -> ConCache<BancoCentral> {
    ConCache::nuevo(
        BancoCentral::nuevo(configuracion).unwrap(),
        Respaldo::en_memoria().unwrap(),
    )
}

fn fuente(servidor: &MockServer) -> ConCache<BancoCentral> {
    fuente_con(configuracion(servidor.uri()))
}

fn respuesta(observaciones: &[(&str, &str, &str)]) -> ResponseTemplate {
    let observaciones: Vec<_> = observaciones
        .iter()
        .map(|(fecha, valor, estado)| {
            serde_json::json!({"indexDateString": fecha, "value": valor, "statusCode": estado})
        })
        .collect();
    ResponseTemplate::new(200).set_body_json(serde_json::json!({
        "Codigo": 0,
        "Descripcion": "Success",
        "Series": {"seriesId": "F073.UFF.PRE.Z.D", "Obs": observaciones},
        "SeriesInfos": []
    }))
}

fn uf_de_hoy() -> ResponseTemplate {
    respuesta(&[("08-12-2026", "39485.65", "OK")])
}

fn ahora() -> DateTime<Utc> {
    "2026-12-08T15:00:00Z".parse().unwrap()
}

fn dia(anio: i32, mes: u32, dia: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
}

async fn uf(fuente: &ConCache<BancoCentral>) -> ValorIndicador {
    obtener_indicador(fuente, Indicador::Uf, None, ahora())
        .await
        .unwrap()
}

async fn error_de(
    fuente: &ConCache<BancoCentral>,
    indicador: Indicador,
    fecha: Option<NaiveDate>,
) -> (&'static str, String) {
    let error = obtener_indicador(fuente, indicador, fecha, ahora())
        .await
        .unwrap_err();
    (error.codigo(), error.to_string())
}

async fn consultas(servidor: &MockServer) -> usize {
    servidor.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn respuesta_normal_envia_los_parametros_y_usa_la_memoria() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("token", TOKEN))
        .and(query_param("function", "GetSeries"))
        .and(query_param("timeseries", "F073.UFF.PRE.Z.D"))
        .and(query_param("firstdate", "2026-12-08"))
        .and(query_param("lastdate", "2026-12-08"))
        .respond_with(uf_de_hoy())
        .mount(&servidor)
        .await;
    let fuente = fuente(&servidor);

    let primero = uf(&fuente).await;
    let segundo = uf(&fuente).await;

    assert_eq!(primero.valor.to_string(), "39485.65");
    assert_eq!(primero.fecha_vigencia, dia(2026, 12, 8));
    assert_eq!(primero.fuente, FUENTE);
    assert!(!primero.dato_en_cache);
    assert!(segundo.dato_en_cache);
    assert_eq!(segundo.aviso, None);
    assert_eq!(consultas(&servidor).await, 1);
}

#[tokio::test]
async fn omite_los_dias_sin_dato_y_entrega_el_ultimo_vigente() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(respuesta(&[
            ("04-12-2026", "901.5", "OK"),
            ("05-12-2026", "NaN", "ND"),
            ("06-12-2026", "NaN", "ND"),
        ]))
        .mount(&servidor)
        .await;

    let valor = obtener_indicador(
        &fuente(&servidor),
        Indicador::Dolar,
        Some(dia(2026, 12, 6)),
        ahora(),
    )
    .await
    .unwrap();

    assert_eq!(valor.valor.to_string(), "901.5");
    assert_eq!(valor.fecha_vigencia, dia(2026, 12, 4));
}

#[tokio::test]
async fn una_fecha_sin_datos_esta_fuera_de_rango() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(respuesta(&[]))
        .mount(&servidor)
        .await;

    let (codigo, _) = error_de(&fuente(&servidor), Indicador::Uf, Some(dia(1970, 1, 1))).await;

    assert_eq!(codigo, "FECHA_FUERA_DE_RANGO");
}

#[tokio::test]
async fn respuesta_lenta_agota_el_tiempo_y_reintenta_dos_veces() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(uf_de_hoy().set_delay(Duration::from_secs(2)))
        .mount(&servidor)
        .await;

    let (codigo, mensaje) = error_de(&fuente(&servidor), Indicador::Uf, None).await;

    assert_eq!(codigo, "FUENTE_NO_DISPONIBLE");
    assert!(mensaje.contains("tiempo de espera"), "{mensaje}");
    assert_eq!(consultas(&servidor).await, 3);
}

#[tokio::test]
async fn un_error_500_pasajero_se_recupera_al_reintentar() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(2)
        .mount(&servidor)
        .await;
    Mock::given(method("GET"))
        .respond_with(uf_de_hoy())
        .mount(&servidor)
        .await;

    let valor = uf(&fuente(&servidor)).await;

    assert!(!valor.dato_en_cache);
    assert_eq!(consultas(&servidor).await, 3);
}

#[tokio::test]
async fn con_la_fuente_caida_entrega_el_ultimo_valor_guardado_con_aviso() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(uf_de_hoy())
        .up_to_n_times(1)
        .mount(&servidor)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&servidor)
        .await;
    let fuente = fuente(&servidor).con_duracion(Duration::ZERO);

    let bueno = uf(&fuente).await;
    let respaldo = uf(&fuente).await;

    assert_eq!(respaldo.valor, bueno.valor);
    assert_eq!(respaldo.dato_en, bueno.dato_en);
    assert!(respaldo.dato_en_cache);
    assert!(respaldo.aviso.unwrap().contains("2026-12-08"));
}

#[tokio::test]
async fn con_la_fuente_caida_no_usa_el_valor_de_otra_fecha() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(uf_de_hoy())
        .up_to_n_times(1)
        .mount(&servidor)
        .await;
    let fuente = fuente(&servidor);

    uf(&fuente).await;
    let (codigo, _) = error_de(&fuente, Indicador::Uf, Some(dia(2026, 12, 7))).await;

    assert_eq!(codigo, "FUENTE_NO_DISPONIBLE");
}

#[tokio::test]
async fn el_respaldo_queda_en_el_archivo() {
    let ruta = std::env::temp_dir().join(format!("chile-mcp-{}.sqlite", std::process::id()));
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(uf_de_hoy())
        .mount(&servidor)
        .await;
    let primera = ConCache::nuevo(
        BancoCentral::nuevo(configuracion(servidor.uri())).unwrap(),
        Respaldo::abrir(&ruta).unwrap(),
    );
    uf(&primera).await;
    drop(primera);

    let sin_red = ConCache::nuevo(
        BancoCentral::nuevo(configuracion("http://127.0.0.1:1".to_string())).unwrap(),
        Respaldo::abrir(&ruta).unwrap(),
    );
    let valor = uf(&sin_red).await;
    std::fs::remove_file(&ruta).unwrap();

    assert_eq!(valor.valor.to_string(), "39485.65");
    assert!(valor.dato_en_cache);
}

#[tokio::test]
async fn con_la_fuente_caida_y_sin_respaldo_no_inventa_un_valor() {
    let fuente = fuente_con(configuracion("http://127.0.0.1:1".to_string()));

    let (codigo, mensaje) = error_de(&fuente, Indicador::Uf, None).await;

    assert_eq!(codigo, "FUENTE_NO_DISPONIBLE");
    assert!(!mensaje.contains(TOKEN), "{mensaje}");
}

#[tokio::test]
async fn un_rechazo_de_credenciales_no_se_reintenta() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            serde_json::json!({"Codigo": -5, "Descripcion": "Invalid username or password"}),
        ))
        .mount(&servidor)
        .await;

    let (codigo, mensaje) = error_de(&fuente(&servidor), Indicador::Uf, None).await;

    assert_eq!(codigo, "FUENTE_NO_DISPONIBLE");
    assert!(mensaje.contains("-5"), "{mensaje}");
    assert_eq!(consultas(&servidor).await, 1);
}

#[tokio::test]
async fn una_pagina_de_error_con_estado_200_no_es_un_valor() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("\u{feff}<html>Error</html>"))
        .mount(&servidor)
        .await;

    let (codigo, mensaje) = error_de(&fuente(&servidor), Indicador::Uf, None).await;

    assert_eq!(codigo, "FUENTE_NO_DISPONIBLE");
    assert!(mensaje.contains("formato"), "{mensaje}");
}

#[tokio::test]
async fn sin_token_no_consulta_la_fuente() {
    let servidor = MockServer::start().await;
    let fuente = fuente_con(ConfiguracionBde {
        token: None,
        ..configuracion(servidor.uri())
    });

    let (codigo, mensaje) = error_de(&fuente, Indicador::Uf, None).await;

    assert_eq!(codigo, "FUENTE_NO_DISPONIBLE");
    assert!(mensaje.contains("BDE_TOKEN"), "{mensaje}");
    assert_eq!(consultas(&servidor).await, 0);
}

#[tokio::test]
async fn el_indice_del_ipc_se_pide_por_mes_y_usa_la_memoria() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .and(query_param("token", TOKEN))
        .and(query_param("function", "GetSeries"))
        .and(query_param("timeseries", "F074.IPC.IND.Z.EP23.C.M"))
        .and(query_param("firstdate", "2026-11-01"))
        .and(query_param("lastdate", "2026-11-01"))
        .respond_with(respuesta(&[("01-11-2026", "114.77", "OK")]))
        .mount(&servidor)
        .await;
    let fuente = fuente(&servidor);

    let primero = fuente
        .leer(
            Indicador::IpcIndice,
            Some(dia(2026, 11, 1)),
            dia(2026, 12, 8),
        )
        .await
        .unwrap();
    let segundo = fuente
        .leer(
            Indicador::IpcIndice,
            Some(dia(2026, 11, 1)),
            dia(2026, 12, 8),
        )
        .await
        .unwrap();

    assert_eq!(primero.observacion.valor.to_string(), "114.77");
    assert_eq!(primero.observacion.fecha, dia(2026, 11, 1));
    assert!(!primero.dato_en_cache);
    assert!(segundo.dato_en_cache);
    assert_eq!(consultas(&servidor).await, 1);
}

#[tokio::test]
async fn un_mes_del_ipc_sin_publicar_esta_fuera_de_rango() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(respuesta(&[("01-12-2026", "NaN", "ND")]))
        .mount(&servidor)
        .await;

    let error = fuente(&servidor)
        .leer(
            Indicador::IpcIndice,
            Some(dia(2026, 12, 1)),
            dia(2026, 12, 8),
        )
        .await
        .unwrap_err();

    assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
}

#[tokio::test]
async fn si_la_fuente_cae_el_indice_del_ipc_sale_del_respaldo_con_aviso() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(respuesta(&[("01-11-2026", "114.77", "OK")]))
        .up_to_n_times(1)
        .mount(&servidor)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&servidor)
        .await;
    let fuente = fuente_con(configuracion(servidor.uri())).con_duracion(Duration::ZERO);

    fuente
        .leer(
            Indicador::IpcIndice,
            Some(dia(2026, 11, 1)),
            dia(2026, 12, 8),
        )
        .await
        .unwrap();
    let guardado = fuente
        .leer(
            Indicador::IpcIndice,
            Some(dia(2026, 11, 1)),
            dia(2026, 12, 8),
        )
        .await
        .unwrap();

    assert_eq!(guardado.observacion.valor.to_string(), "114.77");
    assert!(guardado.dato_en_cache);
    assert!(guardado.aviso.is_some());
}
