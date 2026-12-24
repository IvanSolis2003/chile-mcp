# Normativa

Los topes, tasas y jornadas que usan las calculadoras viven en `data/normativa/`, un archivo por tema: `honorarios`, `jornada`, `ingreso_minimo`, `indemnizaciones` y `feriado`. Se incluyen en el binario al compilar y ningún valor está escrito en el código.

## Formato

Cada parámetro es un objeto con estos campos:

| Campo | Significado |
| --- | --- |
| `clave` | Nombre del parámetro dentro del tema, por ejemplo `retencion`. |
| `valor` | Número como texto, para no perder decimales. |
| `unidad` | `fraccion`, `horas`, `clp`, `uf` o `ingresos_minimos_mensuales`. |
| `vigente_desde` | Primer día en que rige. Puede ser nulo solo en el primer valor de una serie. |
| `vigente_hasta` | Último día en que rige. Puede ser nulo solo en el último valor de una serie. |
| `norma` | Ley o artículo que lo fija. |
| `fuente_url` | Página oficial donde se comprobó. |
| `verificado_el` | Fecha de la última comprobación. |
| `nota` | Opcional: límites de la fuente o cómo se interpretó. |

Una serie es el conjunto de valores de una misma `clave`. Sus vigencias no pueden superponerse ni dejar días sin cubrir: una prueba lo comprueba.

## Reglas

- Si no hay un valor vigente para la fecha pedida, el cálculo falla con `PARAMETRO_NO_VIGENTE` y entrega el rango disponible. Nunca se usa el último valor conocido ni se estima.
- Cada respuesta de una calculadora incluye el `desglose`: los pasos, los parámetros usados con su norma, fuente y vigencia, y los supuestos.
- `scripts/verificar_normativa.sh` avisa en CI, sin bloquear, cuando un parámetro lleva más de 180 días sin verificar.

## Pendientes de verificación

- Ingreso mínimo desde el 01-01-2027: se reajusta por IPC y aún no hay monto oficial. No se carga ningún valor.
- Jornada: las fechas salen del cronograma de la Dirección del Trabajo; no se pudo leer el texto de la ley en la BCN.
- Gratificación: el 25 % y el tope de 4,75 ingresos mínimos se tomaron de páginas de la Dirección del Trabajo (60162, 60164 y el dictamen 54/1); no se leyó el texto del artículo 50 en la BCN. La cuota mensual (tope ÷ 12) no figura en fuente oficial.
- Recargo mínimo de la hora extra (50 %): se tomó de la página de la Dirección del Trabajo; no se leyó el texto del artículo 32 en la BCN.
- Retención de honorarios desde 2029: el SII solo informa hasta 2028.
