use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

const NUMERO_MAXIMO: u32 = 99_999_999;
const FUENTE: &str = "calculo_local_modulo_11";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rut {
    numero: u32,
    digito_verificador: char,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ErrorRut {
    #[error("el RUT está vacío")]
    Vacio,
    #[error("el RUT no tiene un formato reconocible")]
    Formato,
    #[error("el dígito verificador no corresponde, se esperaba {esperado}")]
    DigitoVerificador { esperado: char },
}

impl ErrorRut {
    pub fn codigo(&self) -> &'static str {
        "RUT_INVALIDO"
    }
}

pub fn normalizar(texto: &str) -> Result<(u32, char), ErrorRut> {
    let limpio = texto.trim().replace('.', "").to_ascii_uppercase();
    if limpio.is_empty() {
        return Err(ErrorRut::Vacio);
    }

    let mut caracteres = limpio.chars();
    let digito = caracteres.next_back().ok_or(ErrorRut::Vacio)?;
    if !digito.is_ascii_digit() && digito != 'K' {
        return Err(ErrorRut::Formato);
    }

    let resto = caracteres.as_str();
    let cuerpo = resto.strip_suffix('-').unwrap_or(resto);
    if cuerpo.is_empty() || !cuerpo.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ErrorRut::Formato);
    }

    match cuerpo.parse::<u32>() {
        Ok(numero) if (1..=NUMERO_MAXIMO).contains(&numero) => Ok((numero, digito)),
        _ => Err(ErrorRut::Formato),
    }
}

pub fn calcular_digito_verificador(numero: u32) -> char {
    let mut restante = numero;
    let mut factor = 2;
    let mut suma = 0;
    while restante > 0 {
        suma += (restante % 10) * factor;
        restante /= 10;
        factor = if factor == 7 { 2 } else { factor + 1 };
    }

    match 11 - suma % 11 {
        11 => '0',
        10 => 'K',
        valor => char::from(b'0' + valor as u8),
    }
}

pub fn validar(texto: &str) -> Result<Rut, ErrorRut> {
    let (numero, digito_verificador) = normalizar(texto)?;
    let esperado = calcular_digito_verificador(numero);
    if digito_verificador != esperado {
        return Err(ErrorRut::DigitoVerificador { esperado });
    }

    Ok(Rut {
        numero,
        digito_verificador,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ValidacionRut {
    pub valido: bool,
    pub rut: String,
    pub numero: u32,
    pub digito_verificador: String,
    pub fuente: &'static str,
    pub consultado_en: DateTime<Utc>,
}

pub fn validar_rut(texto: &str, ahora: DateTime<Utc>) -> Result<ValidacionRut, ErrorRut> {
    let rut = validar(texto)?;

    Ok(ValidacionRut {
        valido: true,
        rut: rut.to_string(),
        numero: rut.numero(),
        digito_verificador: rut.digito_verificador().to_string(),
        fuente: FUENTE,
        consultado_en: ahora,
    })
}

impl Rut {
    pub fn numero(&self) -> u32 {
        self.numero
    }

    pub fn digito_verificador(&self) -> char {
        self.digito_verificador
    }

    pub fn enmascarado(&self) -> String {
        match self.numero / 1_000_000 {
            0 => format!("xxx-{}", self.digito_verificador),
            millones => format!("{millones}.xxx.xxx-{}", self.digito_verificador),
        }
    }
}

impl FromStr for Rut {
    type Err = ErrorRut;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        validar(texto)
    }
}

impl fmt::Display for Rut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digitos = self.numero.to_string();
        for (posicion, caracter) in digitos.chars().enumerate() {
            if posicion > 0 && (digitos.len() - posicion).is_multiple_of(3) {
                f.write_str(".")?;
            }
            write!(f, "{caracter}")?;
        }
        write!(f, "-{}", self.digito_verificador)
    }
}

impl fmt::Debug for Rut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Rut({})", self.enmascarado())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn acepta_con_y_sin_puntos_y_guion() {
        for texto in ["12.345.678-5", "12345678-5", "123456785", " 12.345.678-5 "] {
            assert_eq!(
                validar(texto).map(|rut| rut.to_string()),
                Ok("12.345.678-5".to_string())
            );
        }
    }

    #[test]
    fn acepta_digito_k_en_mayuscula_o_minuscula() {
        for texto in ["60.803.000-K", "60803000k"] {
            assert_eq!(
                validar(texto).map(|rut| rut.to_string()),
                Ok("60.803.000-K".to_string())
            );
        }
    }

    #[test]
    fn acepta_digito_cero() {
        assert_eq!(
            validar("10.000.004-0").map(|rut| rut.digito_verificador()),
            Ok('0')
        );
    }

    #[test]
    fn formatea_numeros_cortos() {
        assert_eq!(
            validar("1-9").map(|rut| rut.to_string()),
            Ok("1-9".to_string())
        );
        assert_eq!(
            validar("1000-6").map(|rut| rut.to_string()),
            Ok("1.000-6".to_string())
        );
    }

    #[test]
    fn validar_rut_incluye_fuente_y_fecha() {
        let ahora = Utc::now();
        let respuesta = validar_rut("12345678-5", ahora).unwrap();
        assert!(respuesta.valido);
        assert_eq!(respuesta.rut, "12.345.678-5");
        assert_eq!(respuesta.numero, 12_345_678);
        assert_eq!(respuesta.digito_verificador, "5");
        assert_eq!(respuesta.fuente, "calculo_local_modulo_11");
        assert_eq!(respuesta.consultado_en, ahora);
    }

    #[test]
    fn validar_rut_rechaza_digito_incorrecto() {
        assert_eq!(
            validar_rut("12.345.678-9", Utc::now()),
            Err(ErrorRut::DigitoVerificador { esperado: '5' })
        );
    }

    #[test]
    fn informa_el_digito_esperado() {
        let error = ErrorRut::DigitoVerificador { esperado: '5' };
        assert_eq!(validar("12.345.678-9"), Err(error));
        assert_eq!(error.codigo(), "RUT_INVALIDO");
    }

    #[test]
    fn rechaza_textos_sin_formato_de_rut() {
        assert_eq!(validar("   "), Err(ErrorRut::Vacio));
        for texto in [
            "-5",
            "K",
            "12-345678-5",
            "12345678--5",
            "12 345 678-5",
            "abc-1",
            "+1234-3",
            "0-0",
            "123456789-2",
            "12345678-ñ",
        ] {
            assert_eq!(validar(texto), Err(ErrorRut::Formato), "{texto}");
        }
    }

    #[test]
    fn no_expone_el_rut_completo_al_depurar() {
        assert_eq!(
            validar("12.345.678-5").map(|rut| format!("{rut:?}")),
            Ok("Rut(12.xxx.xxx-5)".to_string())
        );
        assert_eq!(
            validar("1000-6").map(|rut| rut.enmascarado()),
            Ok("xxx-6".to_string())
        );
    }

    proptest! {
        #[test]
        fn todo_rut_con_su_digito_correcto_valida(numero in 1..=NUMERO_MAXIMO) {
            let texto = format!("{numero}-{}", calcular_digito_verificador(numero));
            prop_assert_eq!(validar(&texto).map(|rut| rut.numero()), Ok(numero));
        }

        #[test]
        fn cambiar_un_digito_invalida_el_rut(
            numero in 1..=NUMERO_MAXIMO,
            posicion in any::<prop::sample::Index>(),
            salto in 1..=9u8,
        ) {
            let mut cuerpo = numero.to_string().into_bytes();
            let indice = posicion.index(cuerpo.len());
            cuerpo[indice] = b'0' + (cuerpo[indice] - b'0' + salto) % 10;
            let texto = format!(
                "{}-{}",
                String::from_utf8_lossy(&cuerpo),
                calcular_digito_verificador(numero)
            );
            prop_assert!(validar(&texto).is_err());
        }
    }
}
