# Servidor MCP

Expone diecinueve herramientas: `validar_rut`, `obtener_indicador`, `convertir_monto`, `es_feriado`, `listar_feriados`, `es_dia_habil`, `sumar_dias_habiles`, `buscar_comuna`, `listar_comunas`, `calcular_honorarios`, `calcular_hora_extra`, `reajustar_por_ipc`, `calcular_gratificacion`, `crear_recordatorio`, `calcular_feriado_proporcional`, `calcular_finiquito`, `calcular_permiso_circulacion`, `consultar_mes_revision` y `monto_en_palabras`.

Toda respuesta incluye `fuente` y `consultado_en`. Las consultas correctas incluyen además `check_id` y `limitaciones` (ver [docs/rest.md](rest.md#qué-trae-cada-respuesta)). Los errores llegan con `isError` verdadero y un contenido `{"codigo", "mensaje", "check_id"}` con códigos estables: `RUT_INVALIDO`, `FECHA_FUERA_DE_RANGO`, `FUENTE_NO_DISPONIBLE`, `PARAMETRO_INVALIDO`, `PARAMETRO_NO_VIGENTE`, `IPC_NO_PUBLICADO`.

`calcular_honorarios` recibe `monto`, `tipo_monto` (`bruto` o `liquido`) y `fecha_emision`. Los mismos datos y errores salen por REST en `POST /v1/honorarios/calcular` (ver [docs/rest.md](rest.md#calculadoras)).

`calcular_hora_extra` recibe `sueldo_mensual`, `jornada_semanal`, `horas_extra`, `fecha` y, opcional, `recargo` (fracción: `0.5` es 50 %, el mínimo y el valor por defecto). Por REST: `POST /v1/horas-extra/calcular`.

`reajustar_por_ipc` recibe `monto`, `mes_inicial` y `mes_final` (`AAAA-MM`). Por REST: `POST /v1/ipc/reajustar`.

`crear_recordatorio` recibe `titulo`, `fecha`, `dias_aviso` (0 a 30), `ajuste` (`ninguno`, `habil_anterior` o `habil_siguiente`) y, opcional, `descripcion`. Devuelve `fecha_original`, `fecha_final`, `motivo_del_ajuste`, `fecha_aviso` y `contenido_ics`. Por REST: `POST /v1/recordatorios/crear`.

`calcular_gratificacion` recibe `remuneraciones_anuales` y `anio` (modalidad anual, oficial), o `remuneracion_mensual` y `fecha` (referencia mensual **no oficial**). Por REST: `POST /v1/gratificacion/calcular`.

`calcular_permiso_circulacion` recibe `tasacion_fiscal` (pesos enteros) y `anio`. Por REST: `POST /v1/permiso-circulacion/calcular`.

`consultar_mes_revision` recibe `ultimo_digito` (0 a 9; nunca la patente completa) y, opcional, `fecha`. Por REST: `GET /v1/revision-tecnica/mes`.

`monto_en_palabras` recibe `monto` (entero de 1 a 999.999.999.999) y, opcional, `moneda` (`CLP` por defecto, `USD` o `EUR`). Por REST: `POST /v1/montos/en-palabras`.

## Ejecución

| Orden | Uso |
| --- | --- |
| `chile-server http` | MCP en `/mcp` (Streamable HTTP) y [API REST](rest.md) en `/v1`, protegidos con token |
| `chile-server stdio` | MCP por entrada y salida estándar, sin red; los registros salen por stderr |

## Variables de entorno

| Variable | Obligatoria | Descripción |
| --- | --- | --- |
| `BDE_TOKEN` | para indicadores | Token de la API del Banco Central |
| `CHILE_MCP_TOKEN` | en `http` | Token de acceso, mínimo 16 caracteres; se envía como `Authorization: Bearer <token>` |
| `CHILE_MCP_LIMITE_POR_MINUTO` | no | Solicitudes por minuto que se aceptan, por defecto 300 |
| `CHILE_MCP_DIRECCION` | no | Dirección de escucha, por defecto `127.0.0.1:8080` |
| `CHILE_MCP_HOSTS` | no | Nombres de host aceptados en la cabecera `Host`, separados por coma; por defecto `localhost,127.0.0.1,::1`. Al publicar con otro nombre hay que agregarlo |
| `CHILE_MCP_DB` | no | Archivo SQLite con el último valor conocido, por defecto `chile-mcp.sqlite` |

Sin token o con uno incorrecto el servidor responde `401`; con un `Host` no permitido, `403`.

## Conectar Claude Code

```
claude mcp add --transport http chile http://127.0.0.1:8080/mcp --header "Authorization: Bearer <token>"
```

## Desplegar con Docker junto a n8n

`compose.yaml` deja el servidor en la red interna de n8n, sin puertos publicados. Necesita un archivo `.env` con `CHILE_MCP_TOKEN`, `BDE_TOKEN` y, si la red no se llama `n8n_default`, `RED_N8N`.

```
docker compose up -d --build
```

En n8n, el nodo **MCP Client Tool** usa la URL `http://chile-mcp:8080/mcp`, transporte HTTP Streamable y autenticación Bearer con el mismo `CHILE_MCP_TOKEN`.
