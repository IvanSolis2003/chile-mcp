use std::future::Future;
use std::str::FromStr;

use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use utoipa::ToSchema;

const DECIMALES_RESULTADO: u32 = 6;
const FUENTE_LOCAL: &str = "calculo_local";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Indicador {
    Uf,
    Utm,
    Dolar,
    Euro,
    Ipc,
    #[serde(rename = "ipc_indice")]
    IpcIndice,
}

impl Indicador {
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Uf => "uf",
            Self::Utm => "utm",
            Self::Dolar => "dolar",
            Self::Euro => "euro",
            Self::Ipc => "ipc",
            Self::IpcIndice => "ipc_indice",
        }
    }

    pub fn unidad(self) -> &'static str {
        match self {
            Self::Uf | Self::Utm | Self::Dolar | Self::Euro => "CLP",
            Self::Ipc => "porcentaje_mensual",
            Self::IpcIndice => "indice_base_2023",
        }
    }

    pub fn es_mensual(self) -> bool {
        matches!(self, Self::Utm | Self::Ipc | Self::IpcIndice)
    }

    pub fn admite_fecha_futura(self) -> bool {
        matches!(self, Self::Uf | Self::Utm)
    }

    pub fn desde(self, fecha: NaiveDate) -> NaiveDate {
        let dias_atras = match self {
            Self::Uf | Self::IpcIndice => 0,
            Self::Utm => u64::from(fecha.day0()),
            Self::Dolar | Self::Euro => 10,
            Self::Ipc => 100,
        };
        fecha
            .checked_sub_days(Days::new(dias_atras))
            .unwrap_or(fecha)
    }

    pub fn vale_para(self, pedida: NaiveDate, vigencia: NaiveDate) -> bool {
        vigencia >= self.desde(pedida) && vigencia <= pedida
    }
}

impl FromStr for Indicador {
    type Err = ErrorIndicador;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim().to_lowercase().as_str() {
            "uf" => Ok(Self::Uf),
            "utm" => Ok(Self::Utm),
            "dolar" | "dólar" => Ok(Self::Dolar),
            "euro" => Ok(Self::Euro),
            "ipc" => Ok(Self::Ipc),
            _ => Err(ErrorIndicador::ParametroInvalido(format!(
                "indicador desconocido '{texto}', usa uf, utm, dolar, euro o ipc"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum Unidad {
    Clp,
    Uf,
    Utm,
    Usd,
    Eur,
}

impl Unidad {
    pub fn indicador(self) -> Option<Indicador> {
        match self {
            Self::Clp => None,
            Self::Uf => Some(Indicador::Uf),
            Self::Utm => Some(Indicador::Utm),
            Self::Usd => Some(Indicador::Dolar),
            Self::Eur => Some(Indicador::Euro),
        }
    }
}

impl FromStr for Unidad {
    type Err = ErrorIndicador;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim().to_uppercase().as_str() {
            "CLP" => Ok(Self::Clp),
            "UF" => Ok(Self::Uf),
            "UTM" => Ok(Self::Utm),
            "USD" => Ok(Self::Usd),
            "EUR" => Ok(Self::Eur),
            _ => Err(ErrorIndicador::ParametroInvalido(format!(
                "unidad desconocida '{texto}', usa CLP, UF, UTM, USD o EUR"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorIndicador {
    #[error("no hay valor de {indicador} para el {fecha}")]
    FechaFueraDeRango {
        indicador: &'static str,
        fecha: NaiveDate,
    },
    #[error("la fuente no está disponible: {0}")]
    FuenteNoDisponible(String),
    #[error("parámetro no válido: {0}")]
    ParametroInvalido(String),
}

impl ErrorIndicador {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::FechaFueraDeRango { .. } => "FECHA_FUERA_DE_RANGO",
            Self::FuenteNoDisponible(_) => "FUENTE_NO_DISPONIBLE",
            Self::ParametroInvalido(_) => "PARAMETRO_INVALIDO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observacion {
    pub fecha: NaiveDate,
    pub valor: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lectura {
    pub observacion: Observacion,
    pub fuente: String,
    pub dato_en: DateTime<Utc>,
    pub dato_en_cache: bool,
    pub aviso: Option<String>,
}

pub trait FuenteIndicadores: Sync {
    fn leer(
        &self,
        indicador: Indicador,
        fecha: Option<NaiveDate>,
        hoy: NaiveDate,
    ) -> impl Future<Output = Result<Lectura, ErrorIndicador>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ValorIndicador {
    pub indicador: Indicador,
    pub valor: Decimal,
    pub unidad: &'static str,
    pub fecha_vigencia: NaiveDate,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
    pub dato_en: DateTime<Utc>,
    pub dato_en_cache: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aviso: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Conversion {
    pub monto: Decimal,
    pub de: Unidad,
    pub a: Unidad,
    pub resultado: Decimal,
    pub tasas: Vec<ValorIndicador>,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
    pub dato_en_cache: bool,
}

pub fn hoy_en_chile(ahora: DateTime<Utc>) -> NaiveDate {
    ahora
        .with_timezone(&chrono_tz::America::Santiago)
        .date_naive()
}

pub async fn obtener_indicador<F: FuenteIndicadores>(
    fuente: &F,
    indicador: Indicador,
    fecha: Option<NaiveDate>,
    ahora: DateTime<Utc>,
) -> Result<ValorIndicador, ErrorIndicador> {
    let hoy = hoy_en_chile(ahora);
    if let Some(pedida) = fecha
        && pedida > hoy
        && !indicador.admite_fecha_futura()
    {
        return Err(ErrorIndicador::FechaFueraDeRango {
            indicador: indicador.codigo(),
            fecha: pedida,
        });
    }

    let lectura = fuente.leer(indicador, fecha, hoy).await?;

    Ok(ValorIndicador {
        indicador,
        valor: lectura.observacion.valor,
        unidad: indicador.unidad(),
        fecha_vigencia: lectura.observacion.fecha,
        fuente: lectura.fuente,
        consultado_en: ahora,
        dato_en: lectura.dato_en,
        dato_en_cache: lectura.dato_en_cache,
        aviso: lectura.aviso,
    })
}

pub async fn convertir_monto<F: FuenteIndicadores>(
    fuente: &F,
    monto: Decimal,
    de: Unidad,
    a: Unidad,
    fecha: Option<NaiveDate>,
    ahora: DateTime<Utc>,
) -> Result<Conversion, ErrorIndicador> {
    let mut tasas = Vec::new();
    let mut resultado = monto;

    if de != a {
        let mut factores = [Decimal::ONE, Decimal::ONE];
        for (factor, unidad) in factores.iter_mut().zip([de, a]) {
            if let Some(indicador) = unidad.indicador() {
                let tasa = obtener_indicador(fuente, indicador, fecha, ahora).await?;
                *factor = tasa.valor;
                tasas.push(tasa);
            }
        }

        let [factor_origen, factor_destino] = factores;
        resultado = monto
            .checked_mul(factor_origen)
            .and_then(|en_pesos| en_pesos.checked_div(factor_destino))
            .ok_or_else(|| {
                ErrorIndicador::ParametroInvalido("el monto está fuera de rango".to_string())
            })?
            .round_dp(DECIMALES_RESULTADO)
            .normalize();
    }

    let mut fuentes: Vec<&str> = tasas.iter().map(|tasa| tasa.fuente.as_str()).collect();
    fuentes.dedup();
    let fuente_usada = if fuentes.is_empty() {
        FUENTE_LOCAL.to_string()
    } else {
        fuentes.join(", ")
    };

    Ok(Conversion {
        monto,
        de,
        a,
        resultado,
        dato_en_cache: tasas.iter().any(|tasa| tasa.dato_en_cache),
        fuente: fuente_usada,
        tasas,
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct FuenteFija;

    impl FuenteIndicadores for FuenteFija {
        async fn leer(
            &self,
            indicador: Indicador,
            fecha: Option<NaiveDate>,
            hoy: NaiveDate,
        ) -> Result<Lectura, ErrorIndicador> {
            let valor = match indicador {
                Indicador::Uf => Decimal::new(3_948_565, 2),
                Indicador::Utm => Decimal::new(69_000, 0),
                Indicador::Dolar => Decimal::new(900, 0),
                Indicador::Euro => Decimal::new(1_000, 0),
                Indicador::Ipc => Decimal::new(3, 1),
                Indicador::IpcIndice => Decimal::new(11_477, 2),
            };
            Ok(Lectura {
                observacion: Observacion {
                    fecha: fecha.unwrap_or(hoy),
                    valor,
                },
                fuente: "fija".to_string(),
                dato_en: DateTime::UNIX_EPOCH,
                dato_en_cache: indicador == Indicador::Euro,
                aviso: None,
            })
        }
    }

    fn dia(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    fn ahora() -> DateTime<Utc> {
        "2026-12-08T15:00:00Z".parse().unwrap()
    }

    async fn convertir(monto: &str, de: Unidad, a: Unidad) -> Conversion {
        let monto = monto.parse().unwrap();
        convertir_monto(&FuenteFija, monto, de, a, None, ahora())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn convierte_35_uf_a_pesos_sin_perder_decimales() {
        let conversion = convertir("35", Unidad::Uf, Unidad::Clp).await;

        assert_eq!(conversion.resultado.to_string(), "1381997.75");
        assert_eq!(conversion.tasas.len(), 1);
        assert_eq!(conversion.tasas[0].valor.to_string(), "39485.65");
        assert_eq!(conversion.tasas[0].fecha_vigencia, dia(2026, 12, 8));
        assert_eq!(conversion.fuente, "fija");
        assert!(!conversion.dato_en_cache);
    }

    #[tokio::test]
    async fn convierte_entre_dos_monedas_y_avisa_si_una_viene_de_cache() {
        let conversion = convertir("100", Unidad::Usd, Unidad::Eur).await;

        assert_eq!(conversion.resultado.to_string(), "90");
        assert_eq!(conversion.tasas.len(), 2);
        assert!(conversion.dato_en_cache);
    }

    #[tokio::test]
    async fn redondea_las_divisiones_a_seis_decimales() {
        let conversion = convertir("1000000", Unidad::Clp, Unidad::Uf).await;

        assert_eq!(conversion.resultado.to_string(), "25.325656");
    }

    #[tokio::test]
    async fn misma_unidad_no_consulta_la_fuente() {
        let conversion = convertir("10.5", Unidad::Uf, Unidad::Uf).await;

        assert_eq!(conversion.resultado.to_string(), "10.5");
        assert!(conversion.tasas.is_empty());
        assert_eq!(conversion.fuente, "calculo_local");
    }

    #[tokio::test]
    async fn rechaza_un_monto_que_desborda() {
        let error = convertir_monto(
            &FuenteFija,
            Decimal::MAX,
            Unidad::Uf,
            Unidad::Clp,
            None,
            ahora(),
        )
        .await
        .unwrap_err();

        assert_eq!(error.codigo(), "PARAMETRO_INVALIDO");
    }

    #[tokio::test]
    async fn rechaza_fechas_futuras_salvo_uf_y_utm() {
        let manana = Some(dia(2026, 12, 9));

        for indicador in [Indicador::Dolar, Indicador::Euro, Indicador::Ipc] {
            let error = obtener_indicador(&FuenteFija, indicador, manana, ahora())
                .await
                .unwrap_err();
            assert_eq!(error.codigo(), "FECHA_FUERA_DE_RANGO");
        }
        for indicador in [Indicador::Uf, Indicador::Utm] {
            assert!(
                obtener_indicador(&FuenteFija, indicador, manana, ahora())
                    .await
                    .is_ok()
            );
        }
    }

    #[test]
    fn cada_indicador_acepta_solo_observaciones_vigentes() {
        let pedida = dia(2026, 12, 13);

        assert!(Indicador::Uf.vale_para(pedida, pedida));
        assert!(!Indicador::Uf.vale_para(pedida, dia(2026, 12, 12)));
        assert!(Indicador::Utm.vale_para(pedida, dia(2026, 12, 1)));
        assert!(!Indicador::Utm.vale_para(pedida, dia(2026, 11, 1)));
        assert!(Indicador::Dolar.vale_para(pedida, dia(2026, 12, 11)));
        assert!(!Indicador::Dolar.vale_para(pedida, dia(2026, 12, 1)));
        assert!(!Indicador::Dolar.vale_para(pedida, dia(2026, 12, 14)));
        assert!(Indicador::Ipc.vale_para(pedida, dia(2026, 10, 1)));
        assert!(Indicador::IpcIndice.vale_para(dia(2026, 11, 1), dia(2026, 11, 1)));
        assert!(!Indicador::IpcIndice.vale_para(dia(2026, 11, 1), dia(2026, 10, 1)));
    }

    #[test]
    fn usa_la_fecha_de_chile_y_no_la_utc() {
        let madrugada_utc = "2026-12-09T01:00:00Z".parse().unwrap();

        assert_eq!(hoy_en_chile(madrugada_utc), dia(2026, 12, 8));
    }

    #[test]
    fn interpreta_codigos_y_unidades() {
        assert_eq!("Dólar".parse(), Ok(Indicador::Dolar));
        assert_eq!("usd".parse(), Ok(Unidad::Usd));
        assert_eq!(
            "ipc".parse::<Unidad>().unwrap_err().codigo(),
            "PARAMETRO_INVALIDO"
        );
        assert_eq!(
            "bitcoin".parse::<Indicador>().unwrap_err().codigo(),
            "PARAMETRO_INVALIDO"
        );
    }
}
