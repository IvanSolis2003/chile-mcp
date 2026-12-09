# Servidor MCP

Expone nueve herramientas: `validar_rut`, `obtener_indicador`, `convertir_monto`, `es_feriado`, `listar_feriados`, `es_dia_habil`, `sumar_dias_habiles`, `buscar_comuna` y `listar_comunas`.

Toda respuesta incluye `fuente` y `consultado_en`. Los errores llegan con `isError` verdadero y un contenido `{"codigo", "mensaje"}` con códigos estables: `RUT_INVALIDO`, `FECHA_FUERA_DE_RANGO`, `FUENTE_NO_DISPONIBLE`, `PARAMETRO_INVALIDO`.

## Ejecución

| Orden | Uso |
| --- | --- |
| `chile-server http` | MCP por HTTP en `/mcp` (Streamable HTTP), protegido con token |
| `chile-server stdio` | MCP por entrada y salida estándar, sin red; los registros salen por stderr |

## Variables de entorno

| Variable | Obligatoria | Descripción |
| --- | --- | --- |
| `BDE_TOKEN` | para indicadores | Token de la API del Banco Central |
| `CHILE_MCP_TOKEN` | en `http` | Token de acceso, mínimo 16 caracteres; se envía como `Authorization: Bearer <token>` |
| `CHILE_MCP_DIRECCION` | no | Dirección de escucha, por defecto `127.0.0.1:8080` |
| `CHILE_MCP_HOSTS` | no | Nombres de host aceptados en la cabecera `Host`, separados por coma; por defecto `localhost,127.0.0.1,::1`. Al publicar con otro nombre hay que agregarlo |
| `CHILE_MCP_DB` | no | Archivo SQLite con el último valor conocido, por defecto `chile-mcp.sqlite` |

Sin token o con uno incorrecto el servidor responde `401`; con un `Host` no permitido, `403`.

## Conectar Claude Code

```
claude mcp add --transport http chile http://127.0.0.1:8080/mcp --header "Authorization: Bearer <token>"
```
