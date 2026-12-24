use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::{
    ErrorCalculo, a_pesos, demasiado_grande, exigir_pesos_enteros, paso, paso_en,
};
use crate::desglose::{Desglose, ParametroUsado};
use crate::indicadores::{
    ErrorIndicador, FuenteIndicadores, Indicador, Lectura, Observacion, hoy_en_chile,
};

const MESES_A_REVISAR: u32 = 6;
const NORMA_INDICE: &str =
    "INE, IPC general base anual 2023 = 100 (serie empalmada), publicado por el Banco Central";
const FUENTE_INDICE: &str =
    "https://si3.bcentral.cl/Siete/ES/Siete/Cuadro/CAP_PRECIOS/MN_CAP_PRECIOS/IPC_EP23";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoReajuste {
    pub monto: Decimal,
    pub mes_inicial: String,
    pub mes_final: String,
    pub monto_reajustado: Decimal,
    pub diferencia: Decimal,
    pub variacion_porcentual: Decimal,
    pub indice_inicial: Decimal,
    pub indice_final: Decimal,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
    pub dato_en: DateTime<Utc>,
    pub dato_en_cache: bool,
    pub aviso: Option<String>,
}

pub fn nombre_del_mes(mes: NaiveDate) -> String {
    format!("{}-{:02}", mes.year(), mes.month())
}

async fn leer_mes<F: FuenteIndicadores>(
    fuente: &F,
    mes: NaiveDate,
    hoy: NaiveDate,
) -> Result<Lectura, ErrorIndicador> {
    let lectura = fuente.leer(Indicador::IpcIndice, Some(mes), hoy).await?;
    if lectura.observacion.fecha != mes {
        return Err(ErrorIndicador::FechaFueraDeRango {
            indicador: Indicador::IpcIndice.codigo(),
            fecha: mes,
        });
    }
    Ok(lectura)
}

async fn ultimo_publicado<F: FuenteIndicadores>(
    fuente: &F,
    desde: NaiveDate,
    hoy: NaiveDate,
) -> Result<Option<NaiveDate>, ErrorCalculo> {
    let mut mes = desde;
    for _ in 0..MESES_A_REVISAR {
        match leer_mes(fuente, mes, hoy).await {
            Ok(_) => return Ok(Some(mes)),
            Err(ErrorIndicador::FechaFueraDeRango { .. }) => {}
            Err(error) => return Err(error.into()),
        }
        mes = match mes.checked_sub_months(Months::new(1)) {
            Some(anterior) => anterior,
            None => break,
        };
    }
    Ok(None)
}

fn indice_usado(mes: NaiveDate, lectura: &Lectura) -> ParametroUsado {
    let fin = mes
        .checked_add_months(Months::new(1))
        .and_then(|siguiente| siguiente.pred_opt());
    ParametroUsado {
        nombre: format!("ipc.indice.{}", nombre_del_mes(mes)),
        valor: lectura.observacion.valor,
        unidad: Indicador::IpcIndice.unidad().to_string(),
        norma: NORMA_INDICE.to_string(),
        fuente_url: FUENTE_INDICE.to_string(),
        vigente_desde: Some(mes),
        vigente_hasta: fin,
    }
}

fn validar(
    monto: Decimal,
    mes_inicial: NaiveDate,
    mes_final: NaiveDate,
) -> Result<Decimal, ErrorCalculo> {
    let monto = exigir_pesos_enteros(monto, "monto")?;
    if mes_final < mes_inicial {
        return Err(ErrorCalculo::ParametroInvalido(
            "el mes final no puede ser anterior al mes inicial".to_string(),
        ));
    }
    Ok(monto)
}

pub async fn reajustar_por_ipc<F: FuenteIndicadores>(
    fuente: &F,
    monto: Decimal,
    mes_inicial: NaiveDate,
    mes_final: NaiveDate,
    ahora: DateTime<Utc>,
) -> Result<CalculoReajuste, ErrorCalculo> {
    let monto = validar(monto, mes_inicial, mes_final)?;

    let hoy = hoy_en_chile(ahora);
    let final_leido = match leer_mes(fuente, mes_final, hoy).await {
        Ok(lectura) => lectura,
        Err(ErrorIndicador::FechaFueraDeRango { .. }) => {
            let mes_de_hoy = hoy.with_day(1).unwrap_or(hoy);
            let anterior = mes_final
                .checked_sub_months(Months::new(1))
                .unwrap_or(mes_final);
            return match ultimo_publicado(fuente, anterior.min(mes_de_hoy), hoy).await? {
                Some(ultimo) => Err(ErrorCalculo::IpcNoPublicado {
                    mes: nombre_del_mes(mes_final),
                    ultimo_disponible: nombre_del_mes(ultimo),
                }),
                None => Err(ErrorIndicador::FechaFueraDeRango {
                    indicador: Indicador::IpcIndice.codigo(),
                    fecha: mes_final,
                }
                .into()),
            };
        }
        Err(error) => return Err(error.into()),
    };
    let inicial_leido = leer_mes(fuente, mes_inicial, hoy).await?;

    reajustar_con_lecturas(
        monto,
        mes_inicial,
        &inicial_leido,
        mes_final,
        &final_leido,
        ahora,
    )
}

pub fn lectura_informada(mes: NaiveDate, indice: Decimal, ahora: DateTime<Utc>) -> Lectura {
    Lectura {
        observacion: Observacion {
            fecha: mes,
            valor: indice,
        },
        fuente: "índice informado por quien llama".to_string(),
        dato_en: ahora,
        dato_en_cache: false,
        aviso: None,
    }
}

pub fn reajustar_con_lecturas(
    monto: Decimal,
    mes_inicial: NaiveDate,
    inicial_leido: &Lectura,
    mes_final: NaiveDate,
    final_leido: &Lectura,
    ahora: DateTime<Utc>,
) -> Result<CalculoReajuste, ErrorCalculo> {
    let monto = validar(monto, mes_inicial, mes_final)?;

    let indice_inicial = inicial_leido.observacion.valor;
    let indice_final = final_leido.observacion.valor;
    if indice_inicial <= Decimal::ZERO {
        return Err(ErrorIndicador::FuenteNoDisponible(
            "la fuente entregó un índice del IPC no válido".to_string(),
        )
        .into());
    }
    let razon = indice_final
        .checked_div(indice_inicial)
        .ok_or_else(demasiado_grande)?;
    let variacion = ((razon - Decimal::ONE) * Decimal::ONE_HUNDRED)
        .round_dp_with_strategy(1, RoundingStrategy::MidpointAwayFromZero)
        .normalize();
    let monto_reajustado = a_pesos(
        monto
            .checked_mul(Decimal::ONE + variacion / Decimal::ONE_HUNDRED)
            .ok_or_else(demasiado_grande)?,
    );
    let diferencia = monto_reajustado - monto;

    let mut avisos: Vec<String> = [&inicial_leido, &final_leido]
        .iter()
        .filter_map(|lectura| lectura.aviso.clone())
        .collect();
    avisos.dedup();

    Ok(CalculoReajuste {
        monto,
        mes_inicial: nombre_del_mes(mes_inicial),
        mes_final: nombre_del_mes(mes_final),
        monto_reajustado,
        diferencia,
        variacion_porcentual: variacion,
        indice_inicial,
        indice_final,
        desglose: Desglose {
            pasos: vec![
                paso("Monto original", "monto informado", monto),
                paso_en(
                    "Índice del mes inicial",
                    "índice general del IPC del mes inicial",
                    indice_inicial,
                    "indice",
                ),
                paso_en(
                    "Índice del mes final",
                    "índice general del IPC del mes final",
                    indice_final,
                    "indice",
                ),
                paso_en(
                    "Variación",
                    "(índice final ÷ índice inicial − 1) × 100, a un decimal",
                    variacion,
                    "porcentaje",
                ),
                paso(
                    "Monto reajustado",
                    "monto × (1 + variación), al peso más cercano",
                    monto_reajustado,
                ),
                paso("Diferencia", "monto reajustado − monto", diferencia),
            ],
            parametros_usados: vec![
                indice_usado(mes_inicial, inicial_leido),
                indice_usado(mes_final, final_leido),
            ],
            supuestos: vec![
                "Se usa el índice general del IPC, no la suma ni la composición de las variaciones mensuales, porque estas ya vienen redondeadas.".to_string(),
                "La variación se redondea a un decimal, como la publica el INE, y con ese valor se reajusta el monto.".to_string(),
                "El contrato define qué meses se comparan y cada cuánto se reajusta; el cálculo compara el índice de los dos meses indicados.".to_string(),
            ],
        },
        fuente: inicial_leido.fuente.clone(),
        consultado_en: ahora,
        dato_en: inicial_leido.dato_en.min(final_leido.dato_en),
        dato_en_cache: inicial_leido.dato_en_cache || final_leido.dato_en_cache,
        aviso: if avisos.is_empty() {
            None
        } else {
            Some(avisos.join(" "))
        },
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct IndicesGrabados {
        disponible: bool,
    }

    const INDICES: [(i32, u32, &str); 5] = [
        (2025, 7, "108.62"),
        (2025, 11, "109.47"),
        (2026, 7, "112.45"),
        (2026, 10, "114.13"),
        (2026, 11, "114.77"),
    ];

    impl FuenteIndicadores for IndicesGrabados {
        async fn leer(
            &self,
            indicador: Indicador,
            fecha: Option<NaiveDate>,
            hoy: NaiveDate,
        ) -> Result<Lectura, ErrorIndicador> {
            if !self.disponible {
                return Err(ErrorIndicador::FuenteNoDisponible("sin red".to_string()));
            }
            assert_eq!(indicador, Indicador::IpcIndice);
            let mes = fecha.unwrap_or(hoy);
            INDICES
                .iter()
                .find(|(anio, numero, _)| mes == dia(*anio, *numero))
                .map(|(anio, numero, valor)| Lectura {
                    observacion: crate::indicadores::Observacion {
                        fecha: dia(*anio, *numero),
                        valor: decimal(valor),
                    },
                    fuente: "grabada".to_string(),
                    dato_en: DateTime::UNIX_EPOCH,
                    dato_en_cache: false,
                    aviso: None,
                })
                .ok_or(ErrorIndicador::FechaFueraDeRango {
                    indicador: indicador.codigo(),
                    fecha: mes,
                })
        }
    }

    fn dia(anio: i32, mes: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, 1).expect("fecha de prueba válida")
    }

    fn decimal(texto: &str) -> Decimal {
        texto.parse().expect("decimal de prueba válido")
    }

    fn ahora() -> DateTime<Utc> {
        "2026-12-24T15:00:00Z".parse().expect("fecha válida")
    }

    async fn reajustar(
        monto: &str,
        inicial: NaiveDate,
        final_: NaiveDate,
    ) -> Result<CalculoReajuste, ErrorCalculo> {
        reajustar_por_ipc(
            &IndicesGrabados { disponible: true },
            decimal(monto),
            inicial,
            final_,
            ahora(),
        )
        .await
    }

    #[tokio::test]
    async fn noviembre_de_2026_tiene_indice_11477_y_variacion_de_12_meses_de_4_8() {
        let calculo = reajustar("500000", dia(2025, 11), dia(2026, 11))
            .await
            .expect("calcula");
        assert_eq!(calculo.indice_final, decimal("114.77"));
        assert_eq!(calculo.variacion_porcentual, decimal("4.8"));
        assert_eq!(calculo.monto_reajustado, decimal("524000"));
        assert_eq!(calculo.mes_inicial, "2025-11");
        assert_eq!(calculo.mes_final, "2026-11");
    }

    #[tokio::test]
    async fn quinientos_mil_de_julio_de_2025_a_julio_de_2026_dan_517500() {
        let calculo = reajustar("500000", dia(2025, 7), dia(2026, 7))
            .await
            .expect("calcula");
        assert_eq!(calculo.variacion_porcentual, decimal("3.5"));
        assert_eq!(calculo.monto_reajustado, decimal("517500"));
        assert_eq!(calculo.diferencia, decimal("17500"));
        assert_eq!(calculo.indice_inicial, decimal("108.62"));
        assert_eq!(calculo.indice_final, decimal("112.45"));
    }

    #[tokio::test]
    async fn el_mismo_mes_da_variacion_cero() {
        let calculo = reajustar("500000", dia(2026, 7), dia(2026, 7))
            .await
            .expect("calcula");
        assert_eq!(calculo.variacion_porcentual, Decimal::ZERO);
        assert_eq!(calculo.monto_reajustado, decimal("500000"));
        assert_eq!(calculo.diferencia, Decimal::ZERO);
    }

    #[tokio::test]
    async fn un_mes_final_anterior_al_inicial_es_un_error() {
        let error = reajustar("500000", dia(2026, 7), dia(2025, 7))
            .await
            .expect_err("falla");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }

    #[tokio::test]
    async fn un_mes_final_sin_publicar_informa_el_ultimo_disponible() {
        let error = reajustar("500000", dia(2026, 7), dia(2026, 12))
            .await
            .expect_err("falla");
        assert_eq!(error.codigo(), "IPC_NO_PUBLICADO");
        assert!(error.to_string().contains("2026-12"));
        assert!(error.to_string().contains("2026-11"));
        let lejano = reajustar("500000", dia(2026, 7), dia(2030, 1))
            .await
            .expect_err("falla");
        assert_eq!(lejano.codigo(), "IPC_NO_PUBLICADO");
        assert!(lejano.to_string().contains("2026-11"));
    }

    #[tokio::test]
    async fn un_mes_inicial_sin_dato_es_fecha_fuera_de_rango() {
        let error = reajustar("500000", dia(1990, 1), dia(2026, 7))
            .await
            .expect_err("falla");
        assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
    }

    #[tokio::test]
    async fn sin_fuente_no_inventa_el_indice() {
        let error = reajustar_por_ipc(
            &IndicesGrabados { disponible: false },
            decimal("500000"),
            dia(2026, 7),
            dia(2026, 11),
            ahora(),
        )
        .await
        .expect_err("falla");
        assert_eq!(error.codigo(), "FUENTE_NO_DISPONIBLE");
    }

    #[tokio::test]
    async fn el_monto_invalido_es_un_error() {
        for monto in ["0", "-500000", "500000.5"] {
            let error = reajustar(monto, dia(2026, 7), dia(2026, 11))
                .await
                .expect_err("falla");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{monto}");
        }
    }

    #[tokio::test]
    async fn el_desglose_trae_pasos_indices_y_supuestos() {
        let calculo = reajustar("500000", dia(2025, 7), dia(2026, 7))
            .await
            .expect("calcula");
        assert_eq!(calculo.desglose.pasos.len(), 6);
        assert_eq!(calculo.desglose.parametros_usados.len(), 2);
        assert_eq!(
            calculo.desglose.parametros_usados[0].nombre,
            "ipc.indice.2025-07"
        );
        assert_eq!(
            calculo.desglose.parametros_usados[1].vigente_hasta,
            NaiveDate::from_ymd_opt(2026, 7, 31)
        );
        assert!(calculo.desglose.supuestos.len() >= 3);
        assert_eq!(calculo.fuente, "grabada");
        assert!(!calculo.dato_en_cache);
        assert_eq!(calculo.aviso, None);
    }
}
