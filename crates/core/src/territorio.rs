use std::sync::LazyLock;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const ARCHIVO: &str = include_str!("../../../data/territorio.json");
const LARGO_MINIMO_APROXIMADO: usize = 3;

static DATOS: LazyLock<Result<Datos, ErrorTerritorio>> =
    LazyLock::new(|| serde_json::from_str(ARCHIVO).map_err(|_| ErrorTerritorio::DatosInvalidos));

#[derive(Debug, Deserialize)]
struct Datos {
    fuente: String,
    territorios: Vec<Territorio>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Tipo {
    Region,
    Provincia,
    Comuna,
}

#[derive(Debug, Deserialize)]
struct Territorio {
    codigo: String,
    nombre: String,
    tipo: Tipo,
    codigo_padre: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
    alias: Vec<String>,
}

impl Territorio {
    fn nombres(&self) -> impl Iterator<Item = String> {
        std::iter::once(&self.nombre)
            .chain(&self.alias)
            .map(|nombre| normalizar(nombre))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorTerritorio {
    #[error("parámetro no válido: {0}")]
    ParametroInvalido(String),
    #[error("el archivo de territorio está dañado")]
    DatosInvalidos,
}

impl ErrorTerritorio {
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::ParametroInvalido(_) => "PARAMETRO_INVALIDO",
            Self::DatosInvalidos => "DATOS_INVALIDOS",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Comuna {
    pub codigo: String,
    pub nombre: String,
    pub provincia: String,
    pub region: String,
    pub codigo_region: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Coincidencia {
    Exacta,
    UnError,
    Parcial,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct ComunaEncontrada {
    #[serde(flatten)]
    pub comuna: Comuna,
    pub coincidencia: Coincidencia,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct BusquedaComunas {
    pub texto: String,
    pub coincidencias: Vec<ComunaEncontrada>,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct ListaComunas {
    pub codigo_region: String,
    pub region: String,
    pub comunas: Vec<Comuna>,
    pub fuente: String,
    pub consultado_en: DateTime<Utc>,
}

fn datos() -> Result<&'static Datos, ErrorTerritorio> {
    DATOS.as_ref().map_err(Clone::clone)
}

fn normalizar(texto: &str) -> String {
    let simple: String = texto
        .to_lowercase()
        .chars()
        .filter_map(|caracter| match caracter {
            'á' => Some('a'),
            'é' => Some('e'),
            'í' => Some('i'),
            'ó' => Some('o'),
            'ú' | 'ü' => Some('u'),
            'ñ' => Some('n'),
            '-' => Some(' '),
            '\'' | '’' | '.' | '\u{300}'..='\u{36f}' => None,
            otro => Some(otro),
        })
        .collect();

    simple.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn difieren_en_una_letra(uno: &str, otro: &str) -> bool {
    let uno: Vec<char> = uno.chars().collect();
    let otro: Vec<char> = otro.chars().collect();
    let (corto, largo) = if uno.len() <= otro.len() {
        (uno, otro)
    } else {
        (otro, uno)
    };
    if largo.len() - corto.len() > 1 {
        return false;
    }

    let iguales = corto.iter().zip(&largo).take_while(|(a, b)| a == b).count();
    let salto_corto = if corto.len() == largo.len() { 1 } else { 0 };

    corto.get(iguales + salto_corto..).unwrap_or_default()
        == largo.get(iguales + 1..).unwrap_or_default()
}

fn contiene_palabras(nombre: &str, buscado: &str) -> bool {
    format!(" {nombre} ").contains(&format!(" {buscado} "))
}

fn comparar(nombre: &str, buscado: &str) -> Option<Coincidencia> {
    if nombre == buscado {
        return Some(Coincidencia::Exacta);
    }
    if buscado.chars().count() < LARGO_MINIMO_APROXIMADO {
        return None;
    }
    if difieren_en_una_letra(nombre, buscado) {
        return Some(Coincidencia::UnError);
    }
    contiene_palabras(nombre, buscado).then_some(Coincidencia::Parcial)
}

fn buscar_territorio(datos: &'static Datos, codigo: Option<&str>) -> Option<&'static Territorio> {
    datos
        .territorios
        .iter()
        .find(|territorio| Some(territorio.codigo.as_str()) == codigo)
}

fn armar_comuna(datos: &'static Datos, territorio: &Territorio) -> Result<Comuna, ErrorTerritorio> {
    let provincia = buscar_territorio(datos, territorio.codigo_padre.as_deref())
        .ok_or(ErrorTerritorio::DatosInvalidos)?;
    let region = buscar_territorio(datos, provincia.codigo_padre.as_deref())
        .ok_or(ErrorTerritorio::DatosInvalidos)?;

    Ok(Comuna {
        codigo: territorio.codigo.clone(),
        nombre: territorio.nombre.clone(),
        provincia: provincia.nombre.clone(),
        region: region.nombre.clone(),
        codigo_region: region.codigo.clone(),
        lat: territorio.lat,
        lng: territorio.lng,
    })
}

fn comunas(datos: &'static Datos) -> impl Iterator<Item = &'static Territorio> {
    datos
        .territorios
        .iter()
        .filter(|territorio| territorio.tipo == Tipo::Comuna)
}

pub fn buscar_comuna(
    texto: &str,
    ahora: DateTime<Utc>,
) -> Result<BusquedaComunas, ErrorTerritorio> {
    let datos = datos()?;
    let buscado = normalizar(texto);

    let mut coincidencias = comunas(datos)
        .filter_map(|territorio| {
            territorio
                .nombres()
                .filter_map(|nombre| comparar(&nombre, &buscado))
                .min()
                .map(|coincidencia| (territorio, coincidencia))
        })
        .map(|(territorio, coincidencia)| {
            Ok(ComunaEncontrada {
                comuna: armar_comuna(datos, territorio)?,
                coincidencia,
            })
        })
        .collect::<Result<Vec<_>, ErrorTerritorio>>()?;
    coincidencias.sort_by(|a, b| {
        (a.coincidencia, &a.comuna.nombre).cmp(&(b.coincidencia, &b.comuna.nombre))
    });

    Ok(BusquedaComunas {
        texto: texto.to_string(),
        coincidencias,
        fuente: datos.fuente.clone(),
        consultado_en: ahora,
    })
}

fn buscar_region(
    datos: &'static Datos,
    texto: &str,
) -> Result<&'static Territorio, ErrorTerritorio> {
    let normalizado = normalizar(texto);
    let sin_prefijo = normalizado.strip_prefix("region ").unwrap_or(&normalizado);
    let buscado = sin_prefijo
        .strip_prefix("del ")
        .or_else(|| sin_prefijo.strip_prefix("de "))
        .unwrap_or(sin_prefijo);
    let codigo = buscado
        .parse::<u8>()
        .ok()
        .map(|numero| format!("{numero:02}"));

    let regiones = || {
        datos
            .territorios
            .iter()
            .filter(|territorio| territorio.tipo == Tipo::Region)
    };
    let mut candidatas: Vec<_> = regiones()
        .filter(|region| {
            codigo.as_ref() == Some(&region.codigo)
                || region.nombres().any(|nombre| nombre == buscado)
        })
        .collect();
    if candidatas.is_empty() && buscado.chars().count() >= LARGO_MINIMO_APROXIMADO {
        candidatas = regiones()
            .filter(|region| {
                region
                    .nombres()
                    .any(|nombre| contiene_palabras(&nombre, buscado))
            })
            .collect();
    }

    match candidatas.as_slice() {
        [unica] => Ok(unica),
        [] => Err(ErrorTerritorio::ParametroInvalido(format!(
            "no existe la región '{texto}', usa su código (01 a 16) o su nombre"
        ))),
        varias => Err(ErrorTerritorio::ParametroInvalido(format!(
            "'{texto}' coincide con varias regiones: {}",
            varias
                .iter()
                .map(|region| region.nombre.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

pub fn listar_comunas(region: &str, ahora: DateTime<Utc>) -> Result<ListaComunas, ErrorTerritorio> {
    let datos = datos()?;
    let region = buscar_region(datos, region)?;
    let mut lista = comunas(datos)
        .map(|territorio| armar_comuna(datos, territorio))
        .collect::<Result<Vec<_>, _>>()?;
    lista.retain(|comuna| comuna.codigo_region == region.codigo);

    Ok(ListaComunas {
        codigo_region: region.codigo.clone(),
        region: region.nombre.clone(),
        comunas: lista,
        fuente: datos.fuente.clone(),
        consultado_en: ahora,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ahora() -> DateTime<Utc> {
        "2026-12-08T15:00:00Z".parse().unwrap()
    }

    fn encontradas(texto: &str) -> Vec<(String, Coincidencia)> {
        buscar_comuna(texto, ahora())
            .unwrap()
            .coincidencias
            .into_iter()
            .map(|encontrada| (encontrada.comuna.nombre, encontrada.coincidencia))
            .collect()
    }

    fn primera(texto: &str) -> (String, Coincidencia) {
        encontradas(texto).remove(0)
    }

    fn exacta(nombre: &str) -> (String, Coincidencia) {
        (nombre.to_string(), Coincidencia::Exacta)
    }

    fn cantidad(region: &str) -> usize {
        listar_comunas(region, ahora()).unwrap().comunas.len()
    }

    #[test]
    fn encuentra_sin_tildes_mayusculas_ni_espacios_exactos() {
        assert_eq!(primera("Valparaiso"), exacta("Valparaíso"));
        assert_eq!(primera("  viña   DEL mar "), exacta("Viña del Mar"));
        assert_eq!(primera("NUNOA"), exacta("Ñuñoa"));
        assert_eq!(primera("Concepcio\u{301}n"), exacta("Concepción"));
    }

    #[test]
    fn entrega_provincia_region_y_coordenadas() {
        let talca = buscar_comuna("Talca", ahora())
            .unwrap()
            .coincidencias
            .remove(0)
            .comuna;

        assert_eq!(talca.codigo, "07101");
        assert_eq!(talca.provincia, "Talca");
        assert_eq!(talca.region, "Maule");
        assert!(talca.lat.is_some() && talca.lng.is_some());
    }

    #[test]
    fn tolera_un_error_de_una_letra() {
        let un_error = |nombre: &str| (nombre.to_string(), Coincidencia::UnError);

        assert_eq!(primera("Conception"), un_error("Concepción"));
        assert_eq!(primera("Rancaga"), un_error("Rancagua"));
        assert_eq!(primera("Temucoo"), un_error("Temuco"));
        assert!(encontradas("Rancg").is_empty());
    }

    #[test]
    fn reconoce_nombres_de_uso_comun() {
        assert_eq!(primera("La Calera"), exacta("Calera"));
        assert_eq!(primera("llay llay"), exacta("Llaillay"));
        assert_eq!(primera("Marchigue"), exacta("Marchihue"));
    }

    #[test]
    fn un_texto_ambiguo_devuelve_todas_ordenadas_por_cercania() {
        assert_eq!(
            encontradas("San Pedro"),
            [
                exacta("San Pedro"),
                ("San Pedro de Atacama".to_string(), Coincidencia::Parcial),
                ("San Pedro de la Paz".to_string(), Coincidencia::Parcial),
            ]
        );
    }

    #[test]
    fn sin_coincidencias_devuelve_una_lista_vacia() {
        for texto in ["Springfield", "", "   ", "de", "x"] {
            assert!(encontradas(texto).is_empty(), "{texto}");
        }
    }

    #[test]
    fn lista_las_comunas_por_codigo_o_nombre() {
        for region in ["07", "7", "Maule", "Región del Maule", "región de maule"] {
            assert_eq!(cantidad(region), 30, "{region}");
        }
        assert_eq!(cantidad("RM"), 52);
        assert_eq!(cantidad("Región Metropolitana"), 52);
        assert_eq!(cantidad("O'Higgins"), 33);
        assert_eq!(cantidad("Región de Los Ríos"), 12);
        assert_eq!(cantidad("Araucanía"), 32);
        assert_eq!(cantidad("aysen"), 10);
    }

    #[test]
    fn una_region_ambigua_o_inexistente_es_un_error() {
        let ambigua = listar_comunas("los", ahora()).unwrap_err();
        let inexistente = listar_comunas("Narnia", ahora()).unwrap_err();

        assert_eq!(ambigua.codigo(), "PARAMETRO_INVALIDO");
        assert!(ambigua.to_string().contains("Los Lagos, Los Ríos"));
        assert_eq!(inexistente.codigo(), "PARAMETRO_INVALIDO");
        assert!(listar_comunas("17", ahora()).is_err());
        assert!(listar_comunas("", ahora()).is_err());
    }

    #[test]
    fn los_datos_son_coherentes() {
        let datos = datos().unwrap();
        let contar = |tipo| {
            datos
                .territorios
                .iter()
                .filter(|territorio| territorio.tipo == tipo)
                .count()
        };

        assert_eq!(contar(Tipo::Region), 16);
        assert_eq!(contar(Tipo::Provincia), 56);
        assert_eq!(contar(Tipo::Comuna), 346);
        for territorio in comunas(datos) {
            let comuna = armar_comuna(datos, territorio).unwrap();
            assert!(comuna.codigo.starts_with(&comuna.codigo_region));
            assert!(comuna.lat.is_some_and(|lat| (-90.0..=-17.0).contains(&lat)));
            assert!(
                comuna
                    .lng
                    .is_some_and(|lng| (-110.0..=-66.0).contains(&lng))
            );
        }
    }
}
