use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use utoipa::ToSchema;

use crate::calculo::ErrorCalculo;

const MONTO_MAXIMO: u64 = 999_999_999_999;
const FUENTE: &str =
    "Cálculo propio de chile-mcp con las reglas de los numerales del español, sin fuentes externas";

const UNIDADES: [&str; 30] = [
    "cero",
    "un",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiún",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];

const DECENAS: [&str; 10] = [
    "",
    "",
    "",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];

const CENTENAS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum Moneda {
    Clp,
    Usd,
    Eur,
}

impl Moneda {
    fn nombre(self, plural: bool) -> &'static str {
        match (self, plural) {
            (Self::Clp, false) => "peso",
            (Self::Clp, true) => "pesos",
            (Self::Usd, false) => "dólar",
            (Self::Usd, true) => "dólares",
            (Self::Eur, false) => "euro",
            (Self::Eur, true) => "euros",
        }
    }
}

impl FromStr for Moneda {
    type Err = ErrorCalculo;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        match texto.trim().to_uppercase().as_str() {
            "CLP" => Ok(Self::Clp),
            "USD" => Ok(Self::Usd),
            "EUR" => Ok(Self::Eur),
            _ => Err(ErrorCalculo::ParametroInvalido(format!(
                "moneda no soportada '{texto}', usa CLP, USD o EUR"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct MontoEnPalabras {
    pub monto: Decimal,
    pub moneda: Moneda,
    pub texto: String,
    pub fuente: &'static str,
    pub consultado_en: DateTime<Utc>,
}

fn hasta_99(numero: u64) -> String {
    match usize::try_from(numero) {
        Ok(posicion) if posicion < UNIDADES.len() => UNIDADES[posicion].to_string(),
        Ok(posicion) => {
            let decena = DECENAS[posicion / 10];
            match posicion % 10 {
                0 => decena.to_string(),
                unidad => format!("{decena} y {}", UNIDADES[unidad]),
            }
        }
        Err(_) => String::new(),
    }
}

fn menor_de_mil(numero: u64) -> String {
    if numero == 100 {
        return "cien".to_string();
    }
    let centena = usize::try_from(numero / 100).unwrap_or_default();
    let resto = numero % 100;
    let mut partes = Vec::new();
    if centena > 0 {
        partes.push(CENTENAS[centena].to_string());
    }
    if resto > 0 {
        partes.push(hasta_99(resto));
    }
    partes.join(" ")
}

fn menor_de_un_millon(numero: u64) -> String {
    let miles = numero / 1_000;
    let unidades = numero % 1_000;
    let mut partes = Vec::new();
    match miles {
        0 => {}
        1 => partes.push("mil".to_string()),
        _ => partes.push(format!("{} mil", menor_de_mil(miles))),
    }
    if unidades > 0 {
        partes.push(menor_de_mil(unidades));
    }
    partes.join(" ")
}

fn en_palabras(numero: u64) -> String {
    let millones = numero / 1_000_000;
    let resto = numero % 1_000_000;
    let mut partes = Vec::new();
    match millones {
        0 => {}
        1 => partes.push("un millón".to_string()),
        _ => partes.push(format!("{} millones", menor_de_un_millon(millones))),
    }
    if resto > 0 {
        partes.push(menor_de_un_millon(resto));
    }
    let mut texto = partes.join(" ");
    if millones > 0 && resto == 0 {
        texto.push_str(" de");
    }
    texto
}

pub fn monto_en_palabras(
    monto: Decimal,
    moneda: Moneda,
    ahora: DateTime<Utc>,
) -> Result<MontoEnPalabras, ErrorCalculo> {
    let fuera_de_rango = || {
        ErrorCalculo::ParametroInvalido(
            "el monto debe ser un número entero entre 1 y 999.999.999.999".to_string(),
        )
    };
    if !monto.fract().is_zero() {
        return Err(fuera_de_rango());
    }
    let numero = monto
        .to_u64()
        .filter(|numero| (1..=MONTO_MAXIMO).contains(numero))
        .ok_or_else(fuera_de_rango)?;

    Ok(MontoEnPalabras {
        monto: monto.normalize(),
        moneda,
        texto: format!("{} {}", en_palabras(numero), moneda.nombre(numero != 1)),
        fuente: FUENTE,
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn texto(numero: u64) -> String {
        monto_en_palabras(Decimal::from(numero), Moneda::Clp, Utc::now())
            .expect("convierte")
            .texto
    }

    #[test]
    fn los_casos_del_plan() {
        let casos = [
            (1, "un peso"),
            (21, "veintiún pesos"),
            (100, "cien pesos"),
            (101, "ciento un pesos"),
            (1_000, "mil pesos"),
            (21_000, "veintiún mil pesos"),
            (1_000_000, "un millón de pesos"),
            (1_521_000, "un millón quinientos veintiún mil pesos"),
            (1_000_000_000, "mil millones de pesos"),
        ];
        for (numero, esperado) in casos {
            assert_eq!(texto(numero), esperado, "{numero}");
        }
    }

    #[test]
    fn decenas_y_unidades() {
        let casos = [
            (2, "dos pesos"),
            (10, "diez pesos"),
            (16, "dieciséis pesos"),
            (20, "veinte pesos"),
            (22, "veintidós pesos"),
            (29, "veintinueve pesos"),
            (30, "treinta pesos"),
            (31, "treinta y un pesos"),
            (45, "cuarenta y cinco pesos"),
            (99, "noventa y nueve pesos"),
        ];
        for (numero, esperado) in casos {
            assert_eq!(texto(numero), esperado, "{numero}");
        }
    }

    #[test]
    fn centenas() {
        let casos = [
            (110, "ciento diez pesos"),
            (200, "doscientos pesos"),
            (500, "quinientos pesos"),
            (700, "setecientos pesos"),
            (900, "novecientos pesos"),
            (999, "novecientos noventa y nueve pesos"),
        ];
        for (numero, esperado) in casos {
            assert_eq!(texto(numero), esperado, "{numero}");
        }
    }

    #[test]
    fn miles() {
        let casos = [
            (1_001, "mil un pesos"),
            (1_101, "mil ciento un pesos"),
            (2_000, "dos mil pesos"),
            (31_000, "treinta y un mil pesos"),
            (100_000, "cien mil pesos"),
            (101_000, "ciento un mil pesos"),
            (
                999_999,
                "novecientos noventa y nueve mil novecientos noventa y nueve pesos",
            ),
        ];
        for (numero, esperado) in casos {
            assert_eq!(texto(numero), esperado, "{numero}");
        }
    }

    #[test]
    fn millones_y_miles_de_millones() {
        let casos = [
            (1_000_001, "un millón un pesos"),
            (2_000_000, "dos millones de pesos"),
            (21_000_000, "veintiún millones de pesos"),
            (2_500_000, "dos millones quinientos mil pesos"),
            (100_000_000, "cien millones de pesos"),
            (1_001_000_000, "mil un millones de pesos"),
            (2_000_000_000, "dos mil millones de pesos"),
            (1_500_000_000, "mil quinientos millones de pesos"),
            (21_000_000_000, "veintiún mil millones de pesos"),
            (
                999_999_999_999,
                "novecientos noventa y nueve mil novecientos noventa y nueve millones novecientos noventa y nueve mil novecientos noventa y nueve pesos",
            ),
        ];
        for (numero, esperado) in casos {
            assert_eq!(texto(numero), esperado, "{numero}");
        }
    }

    #[test]
    fn las_otras_monedas_concuerdan_en_singular_y_plural() {
        let en = |numero: u64, moneda: Moneda| {
            monto_en_palabras(Decimal::from(numero), moneda, Utc::now())
                .expect("convierte")
                .texto
        };
        assert_eq!(en(1, Moneda::Usd), "un dólar");
        assert_eq!(en(2_000_000, Moneda::Usd), "dos millones de dólares");
        assert_eq!(en(1, Moneda::Eur), "un euro");
        assert_eq!(en(21, Moneda::Eur), "veintiún euros");
    }

    #[test]
    fn la_respuesta_trae_monto_moneda_fuente_y_fecha() {
        let ahora = Utc::now();
        let respuesta =
            monto_en_palabras(Decimal::from(1_500), Moneda::Clp, ahora).expect("convierte");
        assert_eq!(respuesta.monto, Decimal::from(1_500));
        assert_eq!(respuesta.moneda, Moneda::Clp);
        assert!(!respuesta.fuente.is_empty());
        assert_eq!(respuesta.consultado_en, ahora);
    }

    #[test]
    fn rechaza_montos_fuera_de_rango_y_con_decimales() {
        let casos = [
            Decimal::ZERO,
            Decimal::from(-5),
            Decimal::from(1_000_000_000_000_u64),
            "10.5".parse::<Decimal>().expect("decimal"),
            Decimal::MAX,
        ];
        for monto in casos {
            let error =
                monto_en_palabras(monto, Moneda::Clp, Utc::now()).expect_err("no es válido");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{monto}");
        }
    }

    #[test]
    fn acepta_un_entero_escrito_con_decimales_en_cero() {
        let respuesta = monto_en_palabras(
            "2000.00".parse::<Decimal>().expect("decimal"),
            Moneda::Clp,
            Utc::now(),
        )
        .expect("convierte");
        assert_eq!(respuesta.texto, "dos mil pesos");
        assert_eq!(respuesta.monto, Decimal::from(2_000));
    }

    #[test]
    fn la_moneda_se_lee_sin_importar_mayusculas_y_rechaza_las_desconocidas() {
        assert_eq!("clp".parse::<Moneda>().expect("moneda"), Moneda::Clp);
        assert_eq!(" Usd ".parse::<Moneda>().expect("moneda"), Moneda::Usd);
        for texto in ["UF", "UTM", "peso", ""] {
            let error = texto.parse::<Moneda>().expect_err("no soportada");
            assert_eq!(error.codigo(), "PARAMETRO_INVALIDO", "{texto}");
        }
    }
}
