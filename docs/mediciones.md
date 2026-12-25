# Mediciones

Medido el 2026-12-13 en la instancia donde corre el servicio: VM gratuita de Oracle Cloud `VM.Standard.E2.1.Micro` (2 vCPU compartidas, 954 MB de RAM, x86_64), en Santiago, junto a n8n.

## Latencia por herramienta

En milisegundos, 100 solicitudes seguidas por herramienta y por entrada, sin errores.

| Herramienta | REST p50 | REST p95 | MCP p50 | MCP p95 |
| --- | --- | --- | --- | --- |
| `validar_rut` | 0,6 | 0,8 | 0,8 | 1,1 |
| `obtener_indicador` | 0,6 | 0,8 | 0,9 | 1,6 |
| `convertir_monto` | 0,6 | 1,0 | 0,9 | 1,1 |
| `es_feriado` | 0,6 | 1,6 | 0,9 | 1,4 |
| `listar_feriados` | 0,7 | 0,8 | 1,0 | 1,6 |
| `es_dia_habil` | 0,6 | 0,7 | 0,8 | 1,1 |
| `sumar_dias_habiles` | 0,6 | 0,8 | 0,9 | 1,0 |
| `buscar_comuna` | 1,0 | 1,3 | 1,3 | 2,1 |
| `listar_comunas` | 1,0 | 1,2 | 1,6 | 2,8 |

Los indicadores de esta tabla salen de la caché. La primera consulta de un valor va al Banco Central: en 20 fechas distintas, `obtener_indicador` tardó 56,2 ms (p50) y 77,0 ms (p95).

## Memoria

| Momento | Memoria del contenedor |
| --- | --- |
| En reposo | 5,6 MB |
| Después de 1.800 solicitudes | 12,8 MB |

El límite configurado en `compose.yaml` es de 128 MB.

## Versión 0.3.0

Medido el 2026-12-24 en la misma instancia, con la versión 0.3.0 desplegada. Solo REST: 100 solicitudes seguidas por herramienta, sin errores. La columna 0.2.0 es la medición del mismo día, antes del cambio de versión.

| Herramienta | 0.2.0 p50 | 0.2.0 p95 | 0.3.0 p50 | 0.3.0 p95 |
| --- | --- | --- | --- | --- |
| `validar_rut` | 0,6 | 0,8 | 0,6 | 2,4 |
| `obtener_indicador` | 0,6 | 0,7 | 0,6 | 0,7 |
| `convertir_monto` | 0,6 | 0,8 | 0,6 | 1,3 |
| `es_feriado` | 0,6 | 0,7 | 0,6 | 0,8 |
| `listar_feriados` | 0,6 | 1,3 | 0,6 | 1,3 |
| `es_dia_habil` | 0,6 | 0,7 | 0,6 | 0,8 |
| `sumar_dias_habiles` | 0,6 | 0,7 | 0,6 | 0,8 |
| `buscar_comuna` | 1,0 | 1,2 | 0,9 | 1,1 |
| `listar_comunas` | 1,0 | 1,5 | 1,0 | 1,2 |
| `calcular_honorarios` | | | 0,6 | 0,8 |
| `calcular_hora_extra` | | | 0,6 | 0,8 |
| `reajustar_por_ipc` | | | 0,6 | 0,8 |
| `calcular_gratificacion` | | | 0,6 | 1,0 |
| `crear_recordatorio` | | | 0,6 | 1,5 |
| `calcular_feriado_proporcional` | | | 0,6 | 0,9 |
| `calcular_finiquito` | | | 0,7 | 1,0 |

Las calculadoras responden con la misma mediana que las herramientas originales (0,6 a 0,7 ms). El p95 de `validar_rut` subió de 0,8 a 2,4 ms con la mediana igual; es una sola serie de 100 solicitudes en una máquina compartida y no se repitió, así que no se tomó como un cambio real.

| Momento | Memoria del contenedor |
| --- | --- |
| En reposo con la 0.2.0 (2 días encendida) | 5,4 MB |
| En reposo con la 0.3.0 recién desplegada | 5,7 MB |
| Después de 1.600 solicitudes con la 0.3.0 | 6,0 MB |

La imagen pasó de 162 MB a 164 MB.

## Versión 0.4.0

Medido el 2026-12-25 en la misma instancia, con la versión 0.4.0 desplegada. Solo REST: 100 solicitudes seguidas por herramienta (1.900 en total), sin errores. La columna 0.3.0 es la medición del 2026-12-24.

| Herramienta | 0.3.0 p50 | 0.3.0 p95 | 0.4.0 p50 | 0.4.0 p95 |
| --- | --- | --- | --- | --- |
| `validar_rut` | 0,6 | 2,4 | 0,6 | 0,7 |
| `obtener_indicador` | 0,6 | 0,7 | 0,6 | 0,8 |
| `convertir_monto` | 0,6 | 1,3 | 0,6 | 0,7 |
| `es_feriado` | 0,6 | 0,8 | 0,6 | 0,7 |
| `listar_feriados` | 0,6 | 1,3 | 0,6 | 0,7 |
| `es_dia_habil` | 0,6 | 0,8 | 0,6 | 0,7 |
| `sumar_dias_habiles` | 0,6 | 0,8 | 0,6 | 0,7 |
| `buscar_comuna` | 0,9 | 1,1 | 0,9 | 1,1 |
| `listar_comunas` | 1,0 | 1,2 | 0,9 | 1,1 |
| `calcular_honorarios` | 0,6 | 0,8 | 0,6 | 0,7 |
| `calcular_hora_extra` | 0,6 | 0,8 | 0,6 | 0,7 |
| `reajustar_por_ipc` | 0,6 | 0,8 | 0,6 | 0,8 |
| `calcular_gratificacion` | 0,6 | 1,0 | 0,6 | 0,8 |
| `crear_recordatorio` | 0,6 | 1,5 | 0,6 | 0,7 |
| `calcular_feriado_proporcional` | 0,6 | 0,9 | 0,6 | 1,2 |
| `calcular_finiquito` | 0,7 | 1,0 | 0,7 | 0,9 |
| `consultar_mes_revision` | | | 0,6 | 0,8 |
| `calcular_permiso_circulacion` | | | 0,7 | 0,8 |
| `monto_en_palabras` | | | 0,6 | 1,0 |

Las tres herramientas nuevas responden con la misma mediana que el resto (0,6 a 0,7 ms) y el p95 de las 16 anteriores no empeoró. El p95 de `calcular_feriado_proporcional` subió de 0,9 a 1,2 ms con la mediana igual; es una sola serie de 100 solicitudes en una máquina compartida y no se repitió, así que no se tomó como un cambio real.

| Momento | Memoria del contenedor |
| --- | --- |
| En reposo con la 0.3.0 recién desplegada | 5,7 MB |
| En reposo con la 0.4.0 antes de medir | 6,3 MB |
| Después de 1.900 solicitudes con la 0.4.0 | 6,7 MB |

La imagen se mantiene en 164 MB.

## Cómo se midió

Las solicitudes se hicieron desde la propia máquina hacia el contenedor por la red de Docker, una a la vez y a un ritmo bajo el límite por minuto, con `curl` y su `time_total`. No incluyen la latencia de internet ni la del modelo de IA que use las herramientas.
