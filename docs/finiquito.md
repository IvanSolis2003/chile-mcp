# Feriado proporcional y finiquito

Reglas que implementan `calcular_feriado_proporcional` y `calcular_finiquito`. Cada regla indica su fuente y si se verificó. **Las dos herramientas son experimentales** hasta que un contador o abogado laboral las revise; la respuesta lo indica con `experimental: true`.

Estado de las fuentes: se leyeron las páginas de la Dirección del Trabajo (DT) citadas abajo. **No se pudo leer el texto del Código del Trabajo** (la Biblioteca del Congreso Nacional no entrega el texto a lectores automáticos): los artículos se conocen por lo que citan los dictámenes de la DT. Antes de publicar en la web hay que contrastarlos con el texto vigente.

## Fuentes leídas

| Clave | Fuente | Fecha en la página |
| --- | --- | --- |
| DT-60200 | [¿Cómo se calcula el feriado proporcional?](https://dt.gob.cl/portal/1628/w3-article-60200.html) | Última modificación 10-02-2022. Cita los dictámenes 3343/49 (2014), 799/67 (2000) y 13/06 (2004) |
| ORD-826 | [ORD. 826/13, feriado proporcional, cómputo](https://dt.gob.cl/legislacion/1624/w3-article-94453.html) | 05-03-2007. Cita artículos 69 y 73 y los dictámenes 8413 (1989) y 799/67 |
| DT-60604 | [Límite de la remuneración para la indemnización](https://dt.gob.cl/portal/1628/w3-article-60604.html) | Última modificación 07-10-2021 |
| DT-60590 | [Cómo se cuenta el año de vigencia del contrato](https://www.dt.gob.cl/portal/1628/w3-article-60590.html) | Última modificación 07-10-2021 |
| DT-60600 | [Indemnización sin tope de años](https://www.dt.gob.cl/portal/1628/w3-article-60600.html) | Última modificación 07-10-2021 |
| DT-60609 | [Contratados con un límite inferior al actual](https://www.dt.gob.cl/portal/1628/w3-article-60609.html) | Última modificación 17-06-2024 |
| ORD-2818 | [ORD. 2818, tope de 11 años y base de cálculo](https://www.dt.gob.cl/legislacion/1624/w3-article-109587.html) | 25-05-2016. Cita los artículos 161, 163, 163 bis, 172 y 8° transitorio |

## A) Feriado proporcional

| # | Regla | Fuente |
| --- | --- | --- |
| A1 | Días hábiles de feriado por mes trabajado = días de feriado anual (incluido el progresivo) ÷ 12. Con 15 días: 1,25 | DT-60200, ORD-826 (dictamen 8413/143) |
| A2 | Por cada día suelto = factor mensual ÷ 30 (1,25 ÷ 30 = 0,041667) | DT-60200 |
| A3 | Días hábiles a compensar = factor mensual × meses + factor por día × días. Se mide desde el último período de feriado (o desde la contratación) hasta el término del contrato | DT-60200, art. 73 |
| A4 | Esos días hábiles se cuentan en el calendario **desde el día siguiente al término del contrato**, y a ellos se suman los sábados, domingos y festivos que queden dentro del período | DT-60200, ORD-826 |
| A5 | El sábado se considera siempre inhábil para el feriado (artículo 69). No sirve de base para cubrir una fracción | ORD-826 |
| A6 | Una fracción de día, por ínfima que sea, que no alcanza a valer en el último día hábil entero, se cubre en el día hábil siguiente. Los sábados, domingos y festivos que queden antes de ese día se suman al total | ORD-826 |
| A7 | Se paga el total de días (hábiles con su fracción más los inhábiles) multiplicado por la remuneración diaria | DT-60200 |
| A8 | La remuneración diaria es la remuneración íntegra: el sueldo si es fijo, el promedio de los últimos tres meses trabajados si es variable, y el sueldo más ese promedio si es mixta. La herramienta recibe la remuneración diaria ya calculada | DT-60200 |
| A9 | El feriado no puede compensarse en dinero mientras dure el contrato; solo se paga al término (artículo 73) | ORD-826 |

**Cómo se aplica A4 a A6.** Con N días hábiles enteros y una fracción f:

1. Se recorre el calendario desde el día siguiente al término hasta completar los N días hábiles enteros, anotando los sábados, domingos y festivos que van apareciendo.
2. Si hay fracción, se sigue hasta el siguiente día hábil, anotando también los días inhábiles que lo anteceden.
3. Total de días = días hábiles (con su fracción) + días inhábiles anotados. Los inhábiles que quedan después del último día hábil usado no se cuentan.

**Prueba de referencia de la DT (DT-60200).** Contrato del 15-03-2021 al 17-11-2021, 15 días de feriado anual, 8 meses y 2 días:

- 1,25 × 8 = 10 días; 0,041667 × 2 = 0,083333; días hábiles a indemnizar = 10,08.
- El cómputo parte el 18-11-2021 (el plan dice "contados desde el 18-11-2021"; en la página, la fecha de término es el 17-11-2021 y el 18 es el día siguiente).
- Los 10 días hábiles enteros terminan el 01-12-2021 y la fracción cae el jueves 02-12-2021. Entre el 18-11 y el 02-12 hay cuatro días inhábiles (20, 21, 27 y 28 de noviembre).
- Total: 10,08 + 4 = **14,08 días**. Coincide con el ejemplo de la página.

La prueba usa un calendario de 2021 que existe solo en la prueba, sin agregarlo a `data/`.

**Segundo control (ORD-826).** Relación de tres meses que termina un martes, con 3,75 días a compensar: el miércoles, jueves y viernes cubren 3 días; la fracción de 0,75 pasa al lunes siguiente, de modo que el sábado y el domingo se suman. Total 5,75 días, no 3,75.

### Entradas y validaciones de A

| Campo | Regla |
| --- | --- |
| `meses`, `dias` | Meses de 0 a 11 y días de 0 a 29 desde el último período de feriado. Si el trabajador ya completó un año o más, el feriado de ese período va como `feriado_pendiente` |
| `fecha_termino` | Fecha. Debe haber feriados cargados para los días que se proyectan; si no, `FECHA_FUERA_DE_RANGO` |
| `dias_feriado_anual` | 15 por defecto. Acepta de 15 a 60 (límite de seguridad del programa) |
| `feriado_pendiente` | Días hábiles ya devengados y no tomados, de 0 a 120 (límite de seguridad del programa). Se suman a los proporcionales **antes** de proyectar el calendario (supuesto: la DT no trata este caso en las páginas leídas) |
| `remuneracion_diaria` | Pesos, mayor que 0 |

Respuesta: `dias_habiles` (2 decimales), `dias_inhabiles`, `dias_a_indemnizar` (2 decimales), `monto`, `desglose`. El monto se calcula con los días exactos, sin redondear a 2 decimales, y se redondea una sola vez al peso más cercano.

## B) Finiquito por necesidades de la empresa

Solo el término por necesidades de la empresa (artículo 161, inciso primero).

| # | Regla | Fuente |
| --- | --- | --- |
| B1 | Indemnización por años de servicio: 30 días de la última remuneración mensual devengada por cada año de servicio y fracción superior a seis meses | ORD-2818, DT-60600, DT-60590 |
| B2 | Tiene derecho solo quien completó **a lo menos un año** de contrato. El año se cuenta de una fecha a igual fecha del año siguiente: contratado el 18-04-2017, el año se cumple el 18-04-2018 y un término el 17-04-2018 no lo completa | DT-60590 (artículo 48 del Código Civil) |
| B3 | La fracción cuenta solo si es **superior** a seis meses. Seis meses exactos no suman un año; seis meses y un día sí. Ejemplo de la DT: contrato del 18-04-2017 y término el 19-10-2018 dan un segundo mes de indemnización | DT-60590, ORD-2818 |
| B4 | Máximo de 330 días de remuneración, es decir, 11 años, para contratos desde el 14-08-1981 | ORD-2818, DT-60609 |
| B5 | Contratos anteriores al 14-08-1981 no tienen ese tope. Se rechazan | DT-60600 |
| B6 | Aviso previo: si el empleador no avisó con a lo menos 30 días de anticipación, paga una indemnización sustitutiva equivalente a 30 días de remuneración | DT-60604 |
| B7 | La remuneración mensual que se usa como base no puede superar 90 UF, con la UF del último día del mes anterior al pago. El tope rige para ambas indemnizaciones | DT-60604, ORD-2818 (artículo 172) |
| B8 | La base es la última remuneración mensual devengada: incluye regalías y cotizaciones valorizadas; excluye la asignación familiar, el sobretiempo y los beneficios que se pagan una sola vez al año (gratificaciones anuales, aguinaldos). Con remuneración variable se usa el promedio de los últimos tres meses calendario. La herramienta recibe la base ya calculada | ORD-2818 |
| B9 | Se suman el feriado proporcional y pendiente (parte A) y las remuneraciones pendientes que se informen | Plan |

**Cálculo.** Con `fecha_inicio` y `fecha_termino`:

1. Años completos = mayor n tal que `fecha_inicio` + n años ≤ `fecha_termino`. Si n < 1, no hay indemnización por años de servicio.
2. Se suma un año si `fecha_inicio` + n años + 6 meses < `fecha_termino` (estrictamente). Cuando el día no existe en el mes de llegada (por ejemplo 31 de agosto más 6 meses), se usa el último día de ese mes.
3. Años computables = el menor entre n más la fracción y 11.
4. Base usada = el menor entre `base_indemnizatoria` y 90 × UF. La UF es la del último día del mes anterior a `fecha_pago`.
5. Indemnización por años = años computables × base usada. Aviso previo = base usada, solo si `aviso_30_dias` es no.
6. Total = indemnización por años + aviso previo + feriado + remuneraciones pendientes. **Cada componente se redondea al peso por separado** y el total es la suma de los componentes redondeados.

### Casos que se rechazan, con mensaje claro

| Caso | Cómo se recibe | Código |
| --- | --- | --- |
| Otra causal de término | `causal` distinta de `necesidades_de_la_empresa` | `PARAMETRO_INVALIDO` |
| Contrato anterior al 14-08-1981 | `fecha_inicio` anterior a esa fecha | `PARAMETRO_INVALIDO` |
| Trabajadora de casa particular | `trabajadora_casa_particular` en `true` | `PARAMETRO_INVALIDO` |
| Contrato por obra o faena | `tipo_contrato` distinto de `indefinido` | `PARAMETRO_INVALIDO` |
| Tope o indemnización pactados | `indemnizacion_pactada` en `true` | `PARAMETRO_INVALIDO` |
| Fecha sin feriados cargados | La proyección del feriado sale de los años con datos | `FECHA_FUERA_DE_RANGO` |
| `fecha_termino` anterior a `fecha_inicio`, o `fecha_pago` anterior a `fecha_termino` | | `PARAMETRO_INVALIDO` |
| UF no disponible para la fecha | | `FECHA_FUERA_DE_RANGO` o `FUENTE_NO_DISPONIBLE` |

Los campos `causal`, `tipo_contrato`, `trabajadora_casa_particular` e `indemnizacion_pactada` son obligatorios: la herramienta no puede deducirlos y no debe suponer que no aplican.

### Pruebas límite

Exactamente un año; seis meses exactos; seis meses y un día; 10 años y 7 meses; 11 y 12 años (tope de 330 días); base bajo y sobre 90 UF; con y sin aviso; contrato de menos de un año; 31 de agosto más seis meses.

## Datos que irán en `data/normativa/`

Nada de esto queda fijo en el código. Cada parámetro lleva su norma y su fuente, como los demás:

- En `indemnizaciones.json`: `dias_por_anio_de_servicio` = 30, `fraccion_minima_meses` = 6, `maximo_dias_indemnizacion` = 330, `aviso_previo_dias` = 30 y `dias_por_mes` = 30, junto con el `tope_base_uf` = 90 que ya existía. El máximo de 330 días tiene `vigente_desde` = 14-08-1981 y se consulta con la fecha de **inicio del contrato**: así el corte de los contratos anteriores sale del dato y no del código.
- En `feriado.json` (tema nuevo): `dias_feriado_anual` = 15, `meses_por_anio` = 12 y `dias_por_mes` = 30 (el mes comercial de la DT).

## Qué no hace

- No descuenta el aporte del empleador al seguro de cesantía, cotizaciones, préstamos ni anticipos.
- No considera feriados regionales ni comunales.
- No calcula la base: la recibe ya armada (remuneración variable, regalías).
- No cubre el desahucio escrito, la quiebra del empleador ni los trabajadores con indemnización sin tope.
- Es una estimación y no reemplaza asesoría.

## Puntos abiertos

1. **Texto legal.** No se pudo leer el Código del Trabajo (artículos 67, 69, 73, 161, 163 y 172). Todo se apoya en lo que citan las páginas y dictámenes de la DT. Hay que contrastarlo antes de publicar.
2. **Proyecto de ley que elimina el tope de 330 días** (Boletín 17.394-13, mencionado en un informe de la BCN de junio de 2025). No se pudo ver su estado: los sitios del Senado y la Cámara no entregan la página. Las páginas de la DT leídas son de 2016 a 2024 y siguen mostrando el tope. Si el proyecto fuera ley, el parámetro `maximo_dias_indemnizacion` tendría que cambiar. Hay que confirmarlo en el sitio del Congreso.
3. **Discrepancias menores en las páginas de la DT:** una cita el artículo "7 transitorio" y otras el "8 transitorio"; una escribe "13 de agosto de 1981" y el resto "14 de agosto". No afectan estas herramientas, que rechazan los contratos anteriores al 14-08-1981.
4. **Aviso previo.** La DT lo expresa como "30 días de remuneración"; el cálculo usa la base mensual (30 días de la remuneración mensual). El texto del artículo 161 no se pudo leer.
5. **Revisión profesional.** Hasta que la haga un contador o abogado laboral, las dos herramientas siguen como experimentales.
