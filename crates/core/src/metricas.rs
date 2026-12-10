use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};

type Contadores = BTreeMap<(&'static str, &'static str), u64>;

#[derive(Debug, Default)]
pub struct Metricas {
    consultas: Mutex<Contadores>,
    fuentes: Mutex<Contadores>,
}

fn abrir(contadores: &Mutex<Contadores>) -> MutexGuard<'_, Contadores> {
    contadores.lock().unwrap_or_else(PoisonError::into_inner)
}

fn escribir(
    salida: &mut String,
    metrica: &str,
    ayuda: &str,
    etiqueta: &str,
    contadores: &Mutex<Contadores>,
) {
    let _ = writeln!(salida, "# HELP {metrica} {ayuda}");
    let _ = writeln!(salida, "# TYPE {metrica} counter");
    for ((nombre, resultado), total) in abrir(contadores).iter() {
        let _ = writeln!(
            salida,
            "{metrica}{{{etiqueta}=\"{nombre}\",resultado=\"{resultado}\"}} {total}"
        );
    }
}

impl Metricas {
    pub fn registrar_consulta(&self, herramienta: &'static str, resultado: &'static str) {
        *abrir(&self.consultas)
            .entry((herramienta, resultado))
            .or_default() += 1;
    }

    pub fn registrar_fuente(&self, fuente: &'static str, resultado: &'static str) {
        *abrir(&self.fuentes).entry((fuente, resultado)).or_default() += 1;
    }

    pub fn en_formato_prometheus(&self) -> String {
        let mut salida = String::new();
        escribir(
            &mut salida,
            "chile_consultas_total",
            "Consultas atendidas por herramienta",
            "herramienta",
            &self.consultas,
        );
        escribir(
            &mut salida,
            "chile_fuente_lecturas_total",
            "Lecturas por fuente externa",
            "fuente",
            &self.fuentes,
        );
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acumula_por_nombre_y_resultado() {
        let metricas = Metricas::default();
        metricas.registrar_consulta("validar_rut", "ok");
        metricas.registrar_consulta("validar_rut", "ok");
        metricas.registrar_consulta("validar_rut", "RUT_INVALIDO");
        metricas.registrar_fuente("banco_central", "error");

        let texto = metricas.en_formato_prometheus();
        assert!(
            texto.contains(r#"chile_consultas_total{herramienta="validar_rut",resultado="ok"} 2"#)
        );
        assert!(texto.contains(
            r#"chile_consultas_total{herramienta="validar_rut",resultado="RUT_INVALIDO"} 1"#
        ));
        assert!(texto.contains(
            r#"chile_fuente_lecturas_total{fuente="banco_central",resultado="error"} 1"#
        ));
    }
}
