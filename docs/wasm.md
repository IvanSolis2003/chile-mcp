# WebAssembly

El crate `crates/wasm` compila el núcleo (`crates/core`) a WebAssembly para usarlo en una página web sin servidor. Solo adapta entradas y salidas: ninguna fórmula está copiada, todo el cálculo viene de `core`.

## Qué incluye

Siete funciones, las que no necesitan red ni archivos:

| Función | Entrada (JSON) |
| --- | --- |
| `validar_rut` | `rut` |
| `es_dia_habil` | `fecha`, `calendario` opcional |
| `sumar_dias_habiles` | `fecha`, `dias`, `calendario` opcional |
| `calcular_honorarios` | `monto`, `tipo_monto`, `fecha_emision` |
| `calcular_hora_extra` | `sueldo_mensual`, `jornada_semanal`, `horas_extra`, `fecha`, `recargo` opcional |
| `reajustar_por_ipc` | `monto`, `mes_inicial`, `mes_final`, `indice_inicial`, `indice_final` |
| `calcular_gratificacion` | `remuneraciones_anuales` y `anio`, o `remuneracion_mensual` y `fecha` |

Las consultas que dependen de una fuente externa (indicadores, conversión de montos, feriados al día) quedan fuera. Los feriados y la normativa viajan dentro del módulo, igual que en el servidor.

## Cómo se llama

Cada función recibe dos textos y devuelve otro:

```js
import init, { calcular_honorarios } from "./chile_wasm.js";

await init();
const respuesta = JSON.parse(
  calcular_honorarios(
    JSON.stringify({ monto: 800000, tipo_monto: "bruto", fecha_emision: "2026-06-15" }),
    new Date().toISOString(),
  ),
);
```

- El primer texto es la entrada en JSON, con los mismos campos y nombres que en MCP y REST.
- El segundo es la hora de la consulta en RFC 3339. El módulo no lee el reloj: quien llama la entrega, y de ahí sale `consultado_en`.
- La salida es JSON. Si salió bien trae los mismos campos que REST más `limitaciones`. Si falló trae `codigo` y `mensaje`, con los mismos códigos que MCP y REST (`PARAMETRO_INVALIDO`, `PARAMETRO_NO_VIGENTE`, `RUT_INVALIDO`, etc.).
- No trae `check_id`: ese identificador lo crea el servidor.

## El IPC

En el servidor, `reajustar_por_ipc` busca los índices en el Banco Central. En WebAssembly no hay red, así que los índices entran como parámetros (`indice_inicial`, `indice_final`) y la respuesta indica `índice informado por quien llama` como fuente. Quien llama es responsable de que sean los índices oficiales del INE.

## Privacidad

Los montos se calculan en el equipo de quien usa la página: no viajan a ningún servidor ni quedan en registros.

## Compilar

```
rustup target add wasm32-unknown-unknown
cargo build -p chile-wasm --profile wasm --target wasm32-unknown-unknown --locked
cargo install --locked --version 0.2.130 wasm-bindgen-cli
wasm-bindgen --target web --out-dir paquete target/wasm32-unknown-unknown/wasm/chile_wasm.wasm
```

Para Node usa `--target nodejs`. El perfil `wasm` (en el `Cargo.toml` de la raíz) optimiza por tamaño. La versión de `wasm-bindgen-cli` debe ser igual a la de la dependencia `wasm-bindgen`.

Los tipos de TypeScript de las entradas y las respuestas salen en el archivo `.d.ts` que genera `wasm-bindgen`. Las interfaces están escritas a mano en `crates/wasm/src/lib.rs`: si cambia un campo en `core`, hay que actualizarlas.

## Una sola batería de casos

`pruebas/casos.json` tiene los casos que deben dar el mismo resultado en todos lados: una entrada y los campos esperados, o el código de error. Se ejecuta contra:

- la API REST (`cargo test -p chile-rest`),
- las herramientas MCP (`cargo test -p chile-mcp`),
- el WebAssembly ya compilado, en Node (`node scripts/probar_wasm.cjs <carpeta del paquete nodejs>`).

REST y MCP usan la misma capa de consultas de `core`, de modo que los tres entregan resultados idénticos. Para agregar un caso se escribe una sola vez en el JSON.

## Tamaño

CI informa el tamaño del `.wasm` comprimido con gzip. El límite acordado es 300 KB; la medición actual es de unos 114 KB (323 KB sin comprimir).
