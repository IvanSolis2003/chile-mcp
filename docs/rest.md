# API REST

El mismo proceso que atiende MCP (`chile-server http`) publica la API REST. Las respuestas y los códigos de error son los mismos.

## Rutas

| Ruta | Parámetros |
| --- | --- |
| `GET /v1/rut/validar` | `rut` |
| `GET /v1/indicadores/{codigo}` | `fecha` opcional |
| `GET /v1/conversiones` | `monto`, `de`, `a`, `fecha` opcional |
| `GET /v1/feriados/consultar` | `fecha` |
| `GET /v1/feriados/{anio}` | |
| `GET /v1/dias-habiles/consultar` | `fecha`, `calendario` opcional |
| `GET /v1/dias-habiles/sumar` | `fecha`, `dias`, `calendario` opcional |
| `GET /v1/comunas/buscar` | `texto` |
| `GET /v1/comunas` | `region` |
| `POST /v1/honorarios/calcular` | cuerpo JSON: `monto`, `tipo_monto` (`bruto` o `liquido`), `fecha_emision` |
| `POST /v1/horas-extra/calcular` | cuerpo JSON: `sueldo_mensual`, `jornada_semanal`, `horas_extra`, `fecha`, `recargo` opcional |
| `GET /metrics` | contadores por herramienta y por fuente, en formato Prometheus |
| `GET /health` | sin token |
| `GET /openapi.json` | sin token |

## Qué trae cada respuesta

Además de los datos, toda respuesta incluye `fuente` y `consultado_en`. Las consultas que salen bien suman:

| Campo | Qué es |
| --- | --- |
| `check_id` | Identificador de la consulta, por ejemplo `chk_0123456789ab0001`. También queda en los registros del servidor y en los errores, para rastrear un caso |
| `limitaciones` | Nota con lo que la fuente no cubre o no garantiza |

## Acceso

Todas las rutas, salvo `/health` y `/openapi.json`, piden `Authorization: Bearer <CHILE_MCP_TOKEN>`. El límite es de 300 solicitudes por minuto, compartido con MCP, y se cambia con `CHILE_MCP_LIMITE_POR_MINUTO`.

```
curl -H "Authorization: Bearer <token>" "http://127.0.0.1:8080/v1/indicadores/uf"
```

## Calculadoras

Las calculadoras reciben montos de personas, por eso usan `POST` con un cuerpo JSON y nunca parámetros en la dirección. El servidor no registra los montos.

```
curl -X POST -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"monto": 800000, "tipo_monto": "bruto", "fecha_emision": "2026-06-15"}' \
  "http://127.0.0.1:8080/v1/honorarios/calcular"
```

`calcular_honorarios` devuelve `bruto`, `retencion`, `liquido`, `tasa` y un `desglose` con los pasos, el parámetro normativo usado (con su norma y fuente) y los supuestos. La tasa sale de `data/normativa/` según `fecha_emision`; si no hay una tasa vigente para esa fecha responde `PARAMETRO_NO_VIGENTE`. Los montos van en pesos enteros y se redondean al peso más cercano, como en los ejemplos del SII.

`calcular_hora_extra` devuelve `valor_hora_ordinaria`, `valor_hora_extra`, `total` y el `desglose`. Usa el método de la Dirección del Trabajo: sueldo ÷ 30 × 28 ÷ (4 × jornada semanal), con recargo mínimo de 50 % (`recargo` va como fracción, `0.5`). Solo acepta la jornada máxima vigente en la `fecha` (42 horas desde el 26-04-2026), porque la Dirección del Trabajo solo publica el cálculo para esa jornada. Los resultados se redondean al peso, pero el total se calcula con el valor exacto de la hora: 10 horas con sueldo de $800.000 dan $66.667, no $66.670.

## Errores

El cuerpo es `{"codigo", "mensaje"}`.

| Código | Estado HTTP |
| --- | --- |
| `PARAMETRO_INVALIDO`, `RUT_INVALIDO` | 400 |
| `NO_AUTORIZADO` | 401 |
| `FECHA_FUERA_DE_RANGO`, `PARAMETRO_NO_VIGENTE` | 404 |
| `LIMITE_EXCEDIDO` | 429 |
| `DATOS_INVALIDOS` | 500 |
| `FUENTE_NO_DISPONIBLE` | 503 |

## En n8n

El nodo **HTTP Request** usa `http://chile-mcp:8080/v1/...` con una credencial Bearer Auth que tenga el mismo token.
