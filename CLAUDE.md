# chile-mcp
Servicio en Rust que entrega datos y cálculos de Chile a agentes (MCP) y a flujos (REST).

## Reglas
- Rust estable. `cargo fmt` y `cargo clippy -- -D warnings` sin avisos antes de cada commit.
- Sin `unwrap()` ni `expect()` en código de producción. Errores con `thiserror` en librerías y `anyhow` solo en binarios.
- Toda respuesta de herramienta incluye `fuente` y `consultado_en`. Si el dato viene de caché, incluye `dato_en_cache` y su fecha.
- Nunca inventar un valor si una fuente falla: devolver el último dato guardado con aviso, o el error `FUENTE_NO_DISPONIBLE`.
- No registrar RUT completos en logs: enmascararlos.
- Cada herramienta nueva lleva pruebas unitarias y una prueba de error.
- Sin claves ni tokens en el repositorio: configuración por variables de entorno.
- Versiones de dependencias fijadas. La capa MCP vive en su propio crate.

## Estructura
crates/core, crates/providers, crates/mcp, crates/rest, crates/server, data/, scripts/, docs/
