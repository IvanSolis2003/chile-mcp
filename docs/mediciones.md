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

## Cómo se midió

Las solicitudes se hicieron desde la propia máquina hacia el contenedor por la red de Docker, una a la vez y a un ritmo bajo el límite por minuto, con `curl` y su `time_total`. No incluyen la latencia de internet ni la del modelo de IA que use las herramientas.
