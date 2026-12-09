# chile-mcp

Datos y cálculos de Chile (RUT, indicadores económicos, feriados y comunas) en Rust, pensados para que los usen asistentes de IA mediante el protocolo [MCP](https://modelcontextprotocol.io) y flujos de automatización mediante REST.

**Estado: en construcción.** Hoy funcionan las reglas de negocio y un programa de línea de comandos. Las capas MCP y REST son lo siguiente.

## Qué incluye

| Módulo | Qué hace |
|---|---|
| RUT | Valida y normaliza un RUT, calcula su dígito verificador y lo enmascara para no dejarlo completo en los registros |
| Indicadores | UF, UTM, dólar, euro e IPC desde la API del Banco Central, con conversión de montos entre unidades y por fecha |
| Feriados | Feriados de 2026 y 2027, consulta de un día y cálculo de días hábiles |
| Territorio | Regiones, provincias y comunas, con búsqueda que tolera tildes y errores de escritura |

## Principios

- **Cada respuesta indica su fuente** y cuándo se consultó.
- **Nunca se inventa un valor.** Si el Banco Central no responde, se devuelve el último dato guardado con un aviso, o el error `FUENTE_NO_DISPONIBLE`.
- **El RUT no queda completo en los registros.**
- **Sin `unwrap()` ni `expect()`** en el código de producción, y versiones de dependencias fijas.
- **Datos locales cuando no hay una API confiable**: los feriados y el territorio se guardan en `data/`, con su fuente indicada.

## Tecnologías

Rust 2024, Tokio, reqwest, SQLite (caché de respaldo), `rust_decimal` para los montos, `thiserror` y `anyhow` para los errores, pruebas con `proptest` y `wiremock`, y GitHub Actions con `cargo fmt`, `clippy` y las pruebas.

## Estructura

```
crates/core        reglas de negocio, sin acceso a la red
crates/providers   Banco Central y caché en SQLite
crates/mcp         capa MCP (pendiente)
crates/rest        capa REST (pendiente)
crates/server      programa de línea de comandos
data/              feriados y territorio
docs/              verificación de fuentes
```

## Probar

Necesitas Rust estable. Para consultar indicadores, define `BDE_TOKEN` con las credenciales de la API del Banco Central. `CHILE_MCP_DB` es opcional e indica dónde guardar la caché.

```bash
cargo run -p chile-server -- indicador uf
cargo run -p chile-server -- indicador dolar 2026-12-01
cargo run -p chile-server -- convertir 100000 clp uf
cargo test --workspace
```

## Licencia

[MIT](LICENSE)

## Autor

**Iván Solís** · [Portafolio](https://dev.iasmtech.com) · [GitHub](https://github.com/IvanSolis2003)
