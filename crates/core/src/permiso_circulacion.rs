use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::{
    ErrorCalculo, a_pesos, demasiado_grande, exigir_pesos_enteros, paso, paso_en,
};
use crate::desglose::{Desglose, ParametroUsado};
use crate::normativa::{ErrorNormativa, Parametro, Tema, parametro_vigente};

const TRAMOS: usize = 5;
const ANIO_MINIMO: i32 = 2000;
const ANIO_MAXIMO: i32 = 2100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UtmUsada {
    pub valor: Decimal,
    pub fecha: NaiveDate,
    pub fuente: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct CalculoPermisoCirculacion {
    pub anio: i32,
    pub tasacion_fiscal: Decimal,
    pub tasacion_en_utm: Decimal,
    pub utm: UtmUsada,
    pub minimo_aplicado: bool,
    pub permiso: Decimal,
    pub desglose: Desglose,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn invalido(mensaje: &str) -> ErrorCalculo {
    ErrorCalculo::ParametroInvalido(mensaje.to_string())
}

pub fn validar(tasacion_fiscal: Decimal, anio: i32) -> Result<(), ErrorCalculo> {
    exigir_pesos_enteros(tasacion_fiscal, "valor de la tasación fiscal")?;
    if !(ANIO_MINIMO..=ANIO_MAXIMO).contains(&anio) {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "el año debe estar entre {ANIO_MINIMO} y {ANIO_MAXIMO}"
        )));
    }
    Ok(())
}

pub fn enero_de(anio: i32) -> Result<NaiveDate, ErrorCalculo> {
    NaiveDate::from_ymd_opt(anio, 1, 1).ok_or_else(|| invalido("el año no es válido"))
}

fn leer_escala(
    enero: NaiveDate,
) -> Result<
    (
        Vec<&'static Parametro>,
        Vec<&'static Parametro>,
        &'static Parametro,
    ),
    ErrorCalculo,
> {
    let limites = (1..TRAMOS)
        .map(|numero| {
            parametro_vigente(
                Tema::PermisoCirculacion,
                &format!("limite_tramo_{numero}"),
                enero,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let tasas = (1..=TRAMOS)
        .map(|numero| {
            parametro_vigente(
                Tema::PermisoCirculacion,
                &format!("tasa_tramo_{numero}"),
                enero,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let minimo = parametro_vigente(Tema::PermisoCirculacion, "minimo", enero)?;

    let ascendentes = limites
        .first()
        .is_some_and(|primero| primero.valor > Decimal::ZERO)
        && limites.windows(2).all(|par| par[0].valor < par[1].valor);
    let tasas_validas = tasas.iter().all(|tasa| tasa.valor > Decimal::ZERO);
    if !ascendentes || !tasas_validas || minimo.valor <= Decimal::ZERO {
        return Err(ErrorCalculo::Normativa(ErrorNormativa::DatosInvalidos(
            "permiso_circulacion",
        )));
    }
    Ok((limites, tasas, minimo))
}

fn describir_tramo(posicion: usize, limites: &[&Parametro]) -> String {
    match (
        posicion.checked_sub(1).and_then(|i| limites.get(i)),
        limites.get(posicion),
    ) {
        (None, Some(hasta)) => format!("hasta {} UTM", hasta.valor.normalize()),
        (Some(desde), Some(hasta)) => format!(
            "sobre {} y hasta {} UTM",
            desde.valor.normalize(),
            hasta.valor.normalize()
        ),
        (Some(desde), None) => format!("sobre {} UTM", desde.valor.normalize()),
        (None, None) => "todo el valor".to_string(),
    }
}

pub fn calcular_permiso_circulacion(
    tasacion_fiscal: Decimal,
    anio: i32,
    utm: &UtmUsada,
    ahora: DateTime<Utc>,
) -> Result<CalculoPermisoCirculacion, ErrorCalculo> {
    validar(tasacion_fiscal, anio)?;
    let tasacion = tasacion_fiscal.normalize();
    if utm.valor <= Decimal::ZERO {
        return Err(invalido("el valor de la UTM debe ser mayor que cero"));
    }
    if utm.fecha.year() != anio || utm.fecha.month() != 1 {
        return Err(ErrorCalculo::ParametroInvalido(format!(
            "la UTM entregada no es la de enero de {anio}"
        )));
    }
    let enero = enero_de(anio)?;
    let (limites, tasas, minimo) = leer_escala(enero)?;

    let tasacion_en_utm = tasacion
        .checked_div(utm.valor)
        .ok_or_else(demasiado_grande)?
        .round_dp(4);
    let mut pasos = vec![paso_en(
        "Tasación fiscal en UTM",
        "tasación fiscal ÷ UTM de enero, a 4 decimales",
        tasacion_en_utm,
        "utm",
    )];

    let mut desde = Decimal::ZERO;
    let mut impuesto = Decimal::ZERO;
    for (posicion, tasa) in tasas.iter().enumerate() {
        let hasta = match limites.get(posicion) {
            Some(limite) => Some(
                limite
                    .valor
                    .checked_mul(utm.valor)
                    .ok_or_else(demasiado_grande)?,
            ),
            None => None,
        };
        let tope = hasta.map_or(tasacion, |hasta| hasta.min(tasacion));
        if tope <= desde {
            break;
        }
        let parte = tope - desde;
        let del_tramo = parte.checked_mul(tasa.valor).ok_or_else(demasiado_grande)?;
        impuesto = impuesto
            .checked_add(del_tramo)
            .ok_or_else(demasiado_grande)?;
        pasos.push(paso(
            &format!(
                "Tramo {}: {}",
                posicion + 1,
                describir_tramo(posicion, &limites)
            ),
            &format!(
                "{} de tasación en el tramo × {}",
                parte.normalize(),
                tasa.valor.normalize()
            ),
            del_tramo,
        ));
        desde = tope;
    }
    pasos.push(paso(
        "Impuesto por escala",
        "suma de los tramos, sin redondear",
        impuesto,
    ));

    let minimo_en_pesos = minimo
        .valor
        .checked_mul(utm.valor)
        .ok_or_else(demasiado_grande)?;
    pasos.push(paso(
        "Mínimo del permiso",
        "media UTM de enero, sin redondear",
        minimo_en_pesos,
    ));
    let minimo_aplicado = impuesto < minimo_en_pesos;
    let permiso = a_pesos(impuesto.max(minimo_en_pesos));
    pasos.push(paso(
        "Permiso de circulación",
        "el mayor entre el impuesto por escala y el mínimo, al peso más cercano",
        permiso,
    ));

    let mut parametros_usados: Vec<ParametroUsado> = limites
        .iter()
        .chain(tasas.iter())
        .map(|parametro| ParametroUsado::de(Tema::PermisoCirculacion, parametro))
        .collect();
    parametros_usados.push(ParametroUsado::de(Tema::PermisoCirculacion, minimo));

    let fuente = tasas
        .first()
        .map_or_else(String::new, |tasa| tasa.fuente_url.clone());

    Ok(CalculoPermisoCirculacion {
        anio,
        tasacion_fiscal: tasacion,
        tasacion_en_utm,
        utm: utm.clone(),
        minimo_aplicado,
        permiso,
        desglose: Desglose {
            pasos,
            parametros_usados,
            supuestos: vec![
                "La UTM es la de enero del año del permiso.".to_string(),
                "La escala es progresiva y acumulativa: cada tasa se aplica solo a la parte de la tasación fiscal que cae en su tramo.".to_string(),
                "El monto se redondea al peso más cercano (la mitad hacia arriba) solo al final; el SII no declara la regla de redondeo.".to_string(),
            ],
        },
        fuente,
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().expect("fecha de prueba válida")
    }

    fn pesos(valor: i64) -> Decimal {
        Decimal::from(valor)
    }

    fn utm(valor: i64) -> UtmUsada {
        UtmUsada {
            valor: pesos(valor),
            fecha: fecha("2026-01-01"),
            fuente: "fija".to_string(),
        }
    }

    fn permiso(tasacion: i64, valor_utm: i64) -> CalculoPermisoCirculacion {
        calcular_permiso_circulacion(pesos(tasacion), 2026, &utm(valor_utm), Utc::now())
            .expect("calcula")
    }

    #[test]
    fn el_minimo_publicado_por_el_sii_sale_con_la_utm_de_enero_de_2026() {
        for valor_utm in [69_751, 69_752] {
            let calculo = permiso(3_487_600, valor_utm);
            assert_eq!(calculo.permiso, pesos(34_876), "UTM {valor_utm}");
            let bajo = permiso(1_000_000, valor_utm);
            assert_eq!(bajo.permiso, pesos(34_876), "UTM {valor_utm}");
            assert!(bajo.minimo_aplicado);
        }
        assert!(!permiso(3_487_600, 69_751).minimo_aplicado);
    }

    #[test]
    fn los_cortes_de_cada_tramo_se_calculan_de_forma_acumulativa() {
        let casos = [
            (4_185_060, 41_851),
            (4_185_061, 41_851),
            (8_370_120, 125_552),
            (8_371_120, 125_582),
            (17_437_750, 397_581),
            (27_900_400, 816_087),
            (27_901_400, 816_132),
        ];
        for (tasacion, esperado) in casos {
            assert_eq!(
                permiso(tasacion, 69_751).permiso,
                pesos(esperado),
                "tasación {tasacion}"
            );
        }
    }

    #[test]
    fn un_auto_de_ocho_millones_suma_dos_tramos() {
        let calculo = permiso(8_000_000, 69_751);
        assert_eq!(calculo.permiso, pesos(118_149));
        assert!(!calculo.minimo_aplicado);
        assert_eq!(
            calculo.tasacion_en_utm,
            "114.6937".parse::<Decimal>().expect("decimal")
        );
        let tramos: Vec<&str> = calculo
            .desglose
            .pasos
            .iter()
            .filter(|paso| paso.concepto.starts_with("Tramo"))
            .map(|paso| paso.concepto.as_str())
            .collect();
        assert_eq!(
            tramos,
            ["Tramo 1: hasta 60 UTM", "Tramo 2: sobre 60 y hasta 120 UTM"]
        );
    }

    #[test]
    fn sobre_400_utm_usa_los_cinco_tramos() {
        let calculo = permiso(40_000_000, 69_751);
        let tramos = calculo
            .desglose
            .pasos
            .iter()
            .filter(|paso| paso.concepto.starts_with("Tramo"))
            .count();
        assert_eq!(tramos, 5);
        assert!(
            calculo
                .desglose
                .pasos
                .iter()
                .any(|paso| paso.concepto == "Tramo 5: sobre 400 UTM")
        );
        assert_eq!(calculo.permiso, pesos(1_360_569));
    }

    #[test]
    fn el_desglose_trae_la_escala_completa_y_los_supuestos() {
        let calculo = permiso(8_000_000, 69_751);
        assert_eq!(calculo.desglose.parametros_usados.len(), 10);
        assert!(calculo.fuente.starts_with("https://www.sii.cl/"));
        assert_eq!(calculo.anio, 2026);
        assert_eq!(calculo.utm.valor, pesos(69_751));
        assert_eq!(calculo.desglose.supuestos.len(), 3);
    }

    #[test]
    fn rechaza_tasaciones_y_anios_no_validos() {
        for tasacion in [
            pesos(0),
            pesos(-1),
            "1000.5".parse::<Decimal>().expect("decimal"),
        ] {
            let error = calcular_permiso_circulacion(tasacion, 2026, &utm(69_751), Utc::now())
                .expect_err("no es válida");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{tasacion}");
        }
        for anio in [1999, 2101] {
            let error =
                calcular_permiso_circulacion(pesos(5_000_000), anio, &utm(69_751), Utc::now())
                    .expect_err("año fuera de rango");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{anio}");
        }
    }

    #[test]
    fn rechaza_una_utm_que_no_es_la_de_enero_del_anio() {
        let mut otra = utm(69_751);
        otra.fecha = fecha("2026-02-01");
        let error = calcular_permiso_circulacion(pesos(5_000_000), 2026, &otra, Utc::now())
            .expect_err("no es la de enero");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");

        let mut de_otro_anio = utm(69_751);
        de_otro_anio.fecha = fecha("2025-01-01");
        assert!(
            calcular_permiso_circulacion(pesos(5_000_000), 2026, &de_otro_anio, Utc::now())
                .is_err()
        );

        let error = calcular_permiso_circulacion(pesos(5_000_000), 2026, &utm(0), Utc::now())
            .expect_err("UTM en cero");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }

    #[test]
    fn sin_escala_vigente_para_el_anio_responde_parametro_no_vigente() {
        let mut anterior = utm(66_000);
        anterior.fecha = fecha("2025-01-01");
        let error = calcular_permiso_circulacion(pesos(5_000_000), 2025, &anterior, Utc::now())
            .expect_err("no hay escala verificada para 2025");
        assert_eq!(error.codigo(), "PARAMETRO_NO_VIGENTE");
    }

    #[test]
    fn la_escala_sigue_vigente_en_anios_posteriores_hasta_que_cambie() {
        let mut siguiente = utm(70_000);
        siguiente.fecha = fecha("2027-01-01");
        let calculo = calcular_permiso_circulacion(pesos(5_000_000), 2027, &siguiente, Utc::now())
            .expect("calcula");
        assert_eq!(calculo.anio, 2027);
    }

    #[test]
    fn una_utm_desmedida_no_desborda() {
        let desmedida = UtmUsada {
            valor: Decimal::MAX,
            fecha: fecha("2026-01-01"),
            fuente: "fija".to_string(),
        };
        let error = calcular_permiso_circulacion(pesos(5_000_000), 2026, &desmedida, Utc::now())
            .expect_err("desborda");
        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }
}
