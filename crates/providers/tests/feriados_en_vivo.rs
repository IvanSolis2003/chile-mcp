use std::collections::BTreeMap;
use std::time::Duration;

use chile_core::feriados::listar_feriados;
use chrono::Utc;
use serde::Deserialize;

#[derive(Deserialize)]
struct Respuesta {
    data: Vec<Dia>,
}

#[derive(Deserialize)]
struct Dia {
    date: String,
    inalienable: bool,
}

#[tokio::test]
#[ignore = "consulta una API externa; correr a mano con --ignored"]
async fn el_dataset_coincide_con_la_api_en_vivo() {
    let cliente = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();

    for anio in [2026, 2027] {
        let cuerpo = cliente
            .get(format!("https://api.boostr.cl/holidays/{anio}.json"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .text()
            .await
            .unwrap();
        let publicados: BTreeMap<String, bool> = serde_json::from_str::<Respuesta>(&cuerpo)
            .unwrap()
            .data
            .into_iter()
            .map(|dia| (dia.date, dia.inalienable))
            .collect();
        let propios: BTreeMap<String, bool> = listar_feriados(anio, Utc::now())
            .unwrap()
            .feriados
            .into_iter()
            .map(|feriado| (feriado.fecha.to_string(), feriado.irrenunciable))
            .collect();

        assert_eq!(propios, publicados, "diferencias en {anio}");
    }
}
