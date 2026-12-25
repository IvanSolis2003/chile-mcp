# chile-mcp

Datos y cálculos de Chile (RUT, indicadores económicos, feriados, días hábiles, comunas, retención de honorarios, horas extra, reajuste por IPC, gratificación, feriado proporcional, finiquito, recordatorios de calendario, permiso de circulación, mes de revisión técnica y montos en palabras) en un solo servicio escrito en Rust, para que los usen asistentes de IA mediante el protocolo [MCP](https://modelcontextprotocol.io) y flujos de automatización mediante REST.

Cada respuesta indica su **fuente**, cuándo se consultó, un identificador de consulta (`check_id`) y las limitaciones de esa fuente.

## Tres formas de usarlo

| Entrada | Cómo | Para qué |
|---|---|---|
| MCP por HTTP | `chile-server http`, ruta `/mcp` | Agentes en otro proceso o servidor, como n8n |
| API REST | `chile-server http`, rutas `/v1` | Flujos y programas que hablan HTTP ([detalle](docs/rest.md)) |
| MCP por stdio | `chile-server stdio` | Asistentes en tu equipo, como Claude, sin abrir puertos ([detalle](docs/mcp.md)) |

## Herramientas

| Herramienta MCP | Ruta REST | Qué hace |
|---|---|---|
| `validar_rut` | `GET /v1/rut/validar` | Valida un RUT por módulo 11 y lo normaliza |
| `obtener_indicador` | `GET /v1/indicadores/{codigo}` | UF, UTM, dólar, euro o IPC de hoy o de una fecha |
| `convertir_monto` | `GET /v1/conversiones` | Convierte entre CLP, UF, UTM, USD y EUR |
| `es_feriado` | `GET /v1/feriados/consultar` | Dice si una fecha es feriado nacional |
| `listar_feriados` | `GET /v1/feriados/{anio}` | Feriados de 2026 o 2027 |
| `es_dia_habil` | `GET /v1/dias-habiles/consultar` | Dice si una fecha es hábil, de lunes a viernes o a sábado |
| `sumar_dias_habiles` | `GET /v1/dias-habiles/sumar` | Suma o resta días hábiles |
| `buscar_comuna` | `GET /v1/comunas/buscar` | Busca una comuna tolerando tildes y un error de escritura |
| `listar_comunas` | `GET /v1/comunas` | Comunas de una región |
| `calcular_honorarios` | `POST /v1/honorarios/calcular` | Retención de una boleta de honorarios, de bruto a líquido o al revés |
| `calcular_hora_extra` | `POST /v1/horas-extra/calcular` | Valor de la hora extra y total a pagar con el método de la Dirección del Trabajo |
| `reajustar_por_ipc` | `POST /v1/ipc/reajustar` | Reajusta un monto por la variación del IPC entre dos meses |
| `calcular_gratificacion` | `POST /v1/gratificacion/calcular` | Gratificación legal del artículo 50, anual oficial o mensual de referencia |
| `crear_recordatorio` | `POST /v1/recordatorios/crear` | Evento de calendario (.ics) para un vencimiento, con ajuste al día hábil |
| `calcular_feriado_proporcional` | `POST /v1/feriado-proporcional/calcular` | **Experimental.** Feriado proporcional al término del contrato |
| `calcular_finiquito` | `POST /v1/finiquito/calcular` | **Experimental.** Finiquito por necesidades de la empresa |
| `calcular_permiso_circulacion` | `POST /v1/permiso-circulacion/calcular` | Permiso de circulación según la escala del SII, a partir de la tasación fiscal y la UTM de enero |
| `consultar_mes_revision` | `GET /v1/revision-tecnica/mes` | Mes de la revisión técnica según el último dígito de la patente |
| `monto_en_palabras` | `POST /v1/montos/en-palabras` | Escribe un monto entero en palabras, en pesos, dólares o euros |

Los cálculos de feriados y días hábiles son orientativos: no consideran feriados regionales ni comunales y no son asesoría legal.

Las herramientas de vehículos no piden la patente completa ni datos del propietario: `consultar_mes_revision` recibe solo el último dígito, y el servicio no consulta multas ni el estado de la revisión.

Las calculadoras reciben montos de personas, por eso usan `POST` con un cuerpo JSON y el servidor no los registra. Cada una entrega el desglose paso a paso, la norma y la fuente de cada parámetro (en `data/normativa/`) y sus limitaciones. `calcular_feriado_proporcional` y `calcular_finiquito` son **experimentales** hasta que las revise un contador o abogado laboral ([reglas y fuentes](docs/finiquito.md)). El núcleo también se compila a WebAssembly para usarlo en una página web ([detalle](docs/wasm.md)).

## Instalar

Los indicadores usan la [API del Banco Central de Chile](https://si3.bcentral.cl/estadisticas/Principal1/Web_Services/index.htm), que pide crear una cuenta y un token. El resto funciona sin credenciales.

### Con Docker

```bash
docker build -t chile-mcp:0.4.0 .
export CHILE_MCP_TOKEN="$(openssl rand -hex 32)"
export BDE_TOKEN="<token del Banco Central>"
docker run -d -p 127.0.0.1:8080:8080 -e CHILE_MCP_TOKEN -e BDE_TOKEN chile-mcp:0.4.0
```

Para dejarlo junto a n8n en la misma red de Docker, usa [`compose.yaml`](compose.yaml); los pasos están en [docs/mcp.md](docs/mcp.md#desplegar-con-docker-junto-a-n8n).

### Con un binario

En [Releases](https://github.com/IvanSolis2003/chile-mcp/releases) hay paquetes para Linux x86_64 y ARM64.

El sistema necesita los certificados raíz (`ca-certificates` en Debian y Ubuntu). Sin ellos el programa falla al iniciar con "no se pudo conectar", incluso en cálculos que no usan la red.

### Desde el código

Necesitas Rust estable.

```bash
cargo run -p chile-server -- indicador uf
cargo run -p chile-server -- convertir 100000 clp uf
CHILE_MCP_TOKEN="<al menos 16 caracteres>" cargo run -p chile-server -- http
```

Las variables de entorno están en [docs/mcp.md](docs/mcp.md#variables-de-entorno).

## Conectar con n8n

En un **AI Agent**, agrega la herramienta **MCP Client Tool**:

| Campo | Valor |
|---|---|
| Endpoint | `http://chile-mcp:8080/mcp` |
| Server Transport | HTTP Streamable |
| Authentication | Bearer, con el valor de `CHILE_MCP_TOKEN` |

Hay un flujo listo para importar en [`examples/n8n-agente.json`](examples/n8n-agente.json). Para usar la API sin agente, un nodo **HTTP Request** llama a `http://chile-mcp:8080/v1/...` con la misma credencial.

## Conectar con Claude

**Claude Code**, con el servidor ya levantado:

```bash
claude mcp add --transport http chile http://127.0.0.1:8080/mcp --header "Authorization: Bearer <token>"
```

**Claude Desktop** o Claude Code por stdio, sin abrir puertos:

```json
{
  "mcpServers": {
    "chile": {
      "command": "docker",
      "args": ["run", "-i", "--rm", "-e", "BDE_TOKEN", "chile-mcp:0.4.0", "stdio"],
      "env": { "BDE_TOKEN": "<token del Banco Central>" }
    }
  }
}
```

## Principios

- **Nunca se inventa un valor.** Si el Banco Central no responde, se devuelve el último dato guardado con un aviso, o el error `FUENTE_NO_DISPONIBLE`.
- **El RUT no queda completo en los registros.**
- **Todo lo que expone datos pide token**, con un límite de solicitudes por minuto. Solo `/health` y `/openapi.json` son abiertos.
- **Datos propios cuando no hay una API confiable**: los feriados y el territorio están en `data/`, con su fuente en [docs/fuentes.md](docs/fuentes.md).
- **Ninguna tasa, tope ni jornada está escrita en el código**: salen de `data/normativa/` con su norma y fecha de verificación, y si no hay un valor vigente para la fecha se responde `PARAMETRO_NO_VIGENTE` en vez de estimar. Qué revisar y cuándo está en [docs/mantencion.md](docs/mantencion.md).
- **Sin `unwrap()` ni `expect()`** en el código de producción, y versiones de dependencias fijas.

## Rendimiento

Las latencias por herramienta y la memoria en reposo, medidas en una VM gratuita de Oracle Cloud, están en [docs/mediciones.md](docs/mediciones.md).

## Estructura

```
crates/core        reglas de negocio y consultas comunes a MCP y REST
crates/providers   Banco Central y caché en SQLite
crates/mcp         herramientas MCP
crates/rest        API REST y OpenAPI
crates/server      binario: arranque, token y límite de solicitudes
crates/wasm        núcleo compilado a WebAssembly para la web ([detalle](docs/wasm.md))
data/              feriados, territorio y normativa laboral y tributaria
pruebas/           batería de casos compartida por REST, MCP y WebAssembly
docs/              API, MCP, fuentes y mediciones
examples/          flujo de ejemplo para n8n
```

## Agregar un módulo

1. En `crates/core`, crea el módulo con sus funciones, su tipo de respuesta (con `fuente` y `consultado_en`) y su error con `codigo()`.
2. En `crates/core/src/consultas.rs`, agrega la operación, pásala por `registrar` y convierte el error en `Fallo`.
3. En `crates/mcp/src/servidor.rs`, agrega la herramienta con `#[tool]` y una descripción en español.
4. En `crates/rest`, agrega el manejador y su ruta en `rutas.rs`, y súmalo a `documentacion.rs`.
5. Agrega pruebas en `crates/mcp/tests` y `crates/rest/tests`, incluida al menos una de error.

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Licencia

[MIT](LICENSE)

## Autor

**Iván Solís** · [Portafolio](https://dev.iasmtech.com) · [GitHub](https://github.com/IvanSolis2003)
