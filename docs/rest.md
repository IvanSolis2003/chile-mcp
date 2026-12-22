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

## Errores

El cuerpo es `{"codigo", "mensaje"}`.

| Código | Estado HTTP |
| --- | --- |
| `PARAMETRO_INVALIDO`, `RUT_INVALIDO` | 400 |
| `NO_AUTORIZADO` | 401 |
| `FECHA_FUERA_DE_RANGO` | 404 |
| `LIMITE_EXCEDIDO` | 429 |
| `DATOS_INVALIDOS` | 500 |
| `FUENTE_NO_DISPONIBLE` | 503 |

## En n8n

El nodo **HTTP Request** usa `http://chile-mcp:8080/v1/...` con una credencial Bearer Auth que tenga el mismo token.
