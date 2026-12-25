# Sueldo líquido

Reglas para `calcular_sueldo_liquido` (v0.4, etapa CHM-22). Este documento va **antes** del código: no se programa nada hasta que se apruebe. Cada regla indica su fuente y si se verificó. La herramienta será **experimental** (`experimental: true`) hasta comparar diez liquidaciones reales revisadas por un contador.

Estado de las fuentes: se leyeron las páginas del SII y de la Superintendencia de Pensiones (SP) y de la Dirección del Trabajo (DT) citadas abajo, y el texto completo de la Circular 19 de 2020 del SII, el 25-12-2026. **No se pudo leer** la ficha de ChileAtiende ni el texto de las resoluciones en la Biblioteca del Congreso Nacional (BCN), y las comisiones de "Infórmate y Decide" cargan por script (la tabla salió vacía). Lo no verificado está en la sección "Pendientes de confirmar".

## Fuentes leídas

| Clave | Fuente | Fecha en la página |
| --- | --- | --- |
| SII-IU | [Impuesto Único de Segunda Categoría 2026](https://www.sii.cl/valores_y_fechas/impuesto_2da_categoria/impuesto2026.htm) (tablas mensuales en pesos) | Tabla de diciembre 2026 y de enero 2026. No cita norma ni da la tabla en UTM |
| SII-FAQ | [¿Cómo se calcula el Impuesto Único de Segunda Categoría?](https://www.sii.cl/preguntas_frecuentes/declaracion_renta/001_140_3545.htm) | Actualizada el 07-04-2026. No cita norma |
| SII-C19 | [Circular 19 del SII](https://www.sii.cl/normativa_legislacion/circulares/2020/circu19.pdf) sobre los artículos 42 N° 1, 43 y 47 de la Ley de la Renta | 25-03-2020. Aplica la Ley 21.210 (Diario Oficial del 24-02-2020), vigente desde el 01-01-2020 |
| SP-TOPES | [Topes imponibles definitivos 2026](https://www.spensiones.cl/portal/institucional/594/w3-article-16921.html) | 10-02-2026. Reemplaza a la nota de enero |
| SP-TOPES-ENE | [Topes imponibles provisorios 2026](https://www.spensiones.cl/portal/institucional/594/w3-article-16885.html) | 09-01-2026 |
| SP-COM | [¿En qué consiste la comisión que cobra una AFP?](https://spensiones.cl/portal/institucional/594/w3-article-2810.html) y [¿Cómo puedo saber qué comisión me cobra mi AFP?](https://www.spensiones.cl/portal/institucional/594/w3-article-2815.html) | Sin fecha de página; la primera menciona vigencia desde el 01-10-2025. Las dos listan los mismos siete porcentajes |
| SP-SIS | [¿Quiénes tienen cobertura del SIS?](https://www.spensiones.cl/portal/institucional/594/w3-article-2955.html) | Sin fecha de página. Dice que desde noviembre de 2026 la tasa vigente del SIS para empleadores es 1,79 % de la remuneración imponible |
| DT-CES | [Seguro de cesantía al pasar de plazo fijo a indefinido](https://dt.gob.cl/portal/1628/w3-article-95309.html) | Última modificación 14-03-2025. Cita la Ley 19.728, artículo 5 |
| DT-GRAT | [Gratificación legal](https://dt.gob.cl/portal/1628/w3-article-60162.html) | Ya cargada en `data/normativa/ingreso_minimo.json` |

## Parámetros

Todos irán en `data/normativa/` (tema nuevo `sueldo_liquido`), con norma, fuente, `verificado_el` y vigencia. Ninguno se escribe en el código.

| Parámetro | Valor | Fuente | Frecuencia de cambio |
| --- | --- | --- | --- |
| Tope imponible AFP, salud y accidentes | 90,0 UF desde las remuneraciones de febrero de 2026. Para enero de 2026 rigió el valor provisorio de 89,9 UF | SP-TOPES, SP-TOPES-ENE | Cada enero (y corrección en febrero) |
| Tope imponible del seguro de cesantía | 135,2 UF desde febrero de 2026 (enero: 135,1 UF) | SP-TOPES, SP-TOPES-ENE | Cada enero |
| Cotización obligatoria de pensión | 10 % de la remuneración imponible | **No se leyó en una fuente oficial** (ver pendientes) | Casi nunca |
| Comisión de cada AFP | Capital 1,44 %; Cuprum 1,44 %; Habitat 1,27 %; Modelo 0,58 %; PlanVital 1,16 %; Provida 1,45 %; Uno 0,46 % | SP-COM (lista "actualmente"; sin fecha de la página) | Cada vez que una AFP la cambia; revisar cada mes |
| Salud | 7 % mínimo legal de la remuneración imponible, con el mismo tope | **No se leyó en una fuente oficial** | Casi nunca |
| Seguro de cesantía, trabajador con contrato indefinido | 0,6 % de la remuneración imponible, hasta el tope de cesantía | DT-CES (Ley 19.728, art. 5) | Casi nunca |
| Seguro de cesantía, plazo fijo | El trabajador no cotiza; el empleador paga el 3 % | DT-CES | Casi nunca |
| Gratificación legal | 25 % de lo devengado, con tope de 4,75 ingresos mínimos al año (dividido en 12 para la mensual) | DT-GRAT; ya está en `ingreso_minimo.json` | Con cada ingreso mínimo |
| Ingreso mínimo mensual | $553.553 hasta el 31-12-2026; desde el 01-01-2027 no hay cifra | Ya está en `ingreso_minimo.json` | Cada reajuste |
| Tabla del impuesto único | Ver abajo | SII-IU | Se expresa en UTM, así que no cambia con el año; confirmar cada enero |

### Tabla del impuesto único (en UTM)

La tabla en UTM está en la Circular 19 del SII (SII-C19), que cita el artículo 43 N° 1 de la Ley de la Renta modificado por la Ley 21.210, y dice que "para convertir la tabla precedente a pesos deben multiplicarse los valores anotados en las columnas (2), (3) y (5) por el valor de la UTM del mes respectivo". Los valores de esta tabla son los de esa circular. La página SII-IU publica solo la versión en pesos; con la UTM de diciembre 2026 ($72.802, deducida de que $982.827 = 13,5 × 72.802 exacto) y con la de enero ($69.751, $941.638,50 = 13,5 × 69.751) coinciden.

| Desde (UTM) | Hasta (UTM) | Factor | Cantidad a rebajar (UTM) | Pesos de diciembre 2026 (control) |
| --- | --- | --- | --- | --- |
| 0 | 13,5 | exento | 0 | hasta $982.827 |
| 13,5 | 30 | 0,04 | 0,54 | hasta $2.184.060; rebaja $39.313,08 |
| 30 | 50 | 0,08 | 1,74 | hasta $3.640.100; rebaja $126.675,48 |
| 50 | 70 | 0,135 | 4,49 | hasta $5.096.140; rebaja $326.880,98 |
| 70 | 90 | 0,23 | 11,14 | hasta $6.552.180; rebaja $811.014,28 |
| 90 | 120 | 0,304 | 17,80 | hasta $8.736.240; rebaja $1.295.875,60 |
| 120 | 310 | 0,35 | 23,32 | hasta $22.568.620; rebaja $1.697.742,64 |
| 310 | sin límite | 0,40 | 38,82 | desde $22.568.620; rebaja $2.826.173,64 |

Control hecho: cada límite y cada rebaja en pesos de diciembre, publicada por SII-IU, coincide con la UTM multiplicada por su valor en UTM (por ejemplo, 1,74 × 72.802 = 126.675,48). Las pruebas repetirán esta verificación.

## Fórmula

Todo se calcula en `crates/core` con `rust_decimal`, sin red, reloj ni archivos. La UF, la UTM y el mes entran como parámetros. Se redondea **solo el resultado final**; los montos intermedios van exactos.

1. **Gratificación** (si corresponde): `min(25 % × sueldo_base, 4,75 × ingreso_mínimo ÷ 12)`.
2. **Imponible bruto** = sueldo base + gratificación + otros haberes imponibles (bonos, comisiones, horas extra ya calculadas).
3. **Imponible con tope**: `min(imponible bruto, 90,0 UF × UF)` para AFP y salud, y `min(imponible bruto, 135,2 UF × UF)` para cesantía.
4. **AFP** = (10 % + comisión de la AFP elegida) × imponible con tope.
5. **Salud** = 7 % × imponible con tope. Si el plan de la isapre cuesta más, la diferencia se descuenta aparte, como entrada `salud_adicional` (ver pendientes).
6. **Cesantía del trabajador** = 0,6 % × imponible con tope de cesantía, solo con contrato indefinido; 0 con plazo fijo.
7. **Base del impuesto** = imponible bruto − cotización obligatoria de pensión − salud − cesantía del trabajador (artículo 42 N° 1 de la Ley de la Renta, según SII-C19). La salud se rebaja solo hasta el tope y la cesantía sobre su tope. Si es negativa, 0. Los haberes no imponibles (colación, movilización) no entran a la base ni al tope. Qué pasa con la comisión de la AFP y con la salud sobre el 7 % queda en los pendientes.
8. **Impuesto único** = `base × factor − rebaja_UTM × UTM`, con el tramo que corresponda a la base (comparada contra los límites en UTM × UTM del mes). Exento hasta 13,5 UTM.
9. **Líquido** = imponible bruto + haberes no imponibles − AFP − salud − cesantía − impuesto − otros descuentos informados.

El empleador paga aparte el seguro de invalidez y sobrevivencia (SIS), la parte del seguro de cesantía y la cotización adicional de la reforma de pensiones. Nada de eso se resta al trabajador; la respuesta lo dice en `limitaciones`.

## Cálculo inverso (del líquido deseado al sueldo base)

La función del líquido respecto del sueldo base es continua y creciente: las rebajas de la tabla hacen que el impuesto sea continuo en cada límite de tramo, y el tope solo reduce la pendiente. Por eso:

1. Se busca el sueldo base con bisección sobre el cálculo directo, con tolerancia de un peso, hasta un máximo de 100 iteraciones.
2. Se devuelve el menor sueldo base entero cuyo líquido, calculado con el cálculo directo, sea mayor o igual al deseado; la respuesta incluye ese líquido para que se vea la diferencia (puede quedar unos pesos sobre lo pedido por el redondeo).
3. Si el líquido deseado es mayor que el máximo calculable con el tope de búsqueda, responde `PARAMETRO_INVALIDO`.

## Entradas y salidas propuestas

| Campo | Regla |
| --- | --- |
| `mes` | AAAA-MM. Determina la UF (del último día del mes), la UTM del mes y los parámetros vigentes. Si no hay parámetro vigente, `PARAMETRO_NO_VIGENTE`; nunca se estima |
| `sueldo_base` **o** `liquido_deseado` | Pesos enteros, mayor que 0. Se exige exactamente uno de los dos |
| `afp` | Una de las siete. Otro valor: `PARAMETRO_INVALIDO` |
| `tipo_contrato` | `indefinido` o `plazo_fijo`. Obra o faena queda fuera hasta confirmar la regla |
| `gratificacion` | `legal_mensual` o `ninguna` |
| `otros_haberes_imponibles`, `haberes_no_imponibles`, `otros_descuentos` | Pesos enteros, 0 por defecto |
| `salud_adicional` | Pesos mensuales sobre el 7 %, 0 por defecto |

Respuesta: `liquido`, `imponible`, `descuentos` (AFP, salud, cesantía), `base_impuesto`, `impuesto_unico`, `desglose` con cada paso y parámetro usado, `experimental: true`, `limitaciones`, `fuente`, `consultado_en`.

**Privacidad.** Sueldos y datos personales no se escriben en los registros. REST usa `POST /v1/sueldo-liquido/calcular` con el cuerpo en JSON, nunca parámetros en la URL. MCP y REST devuelven lo mismo y los mismos errores.

## Pruebas

- Con la tabla de diciembre 2026: una base en cada tramo, en cada límite (exacto y un peso sobre) y sobre 310 UTM, contra los montos en pesos del SII.
- Con el tope: un sueldo bajo, uno justo en el tope y uno sobre el tope.
- Plazo fijo contra indefinido; cada AFP; mes sin parámetro vigente; sueldo cero, negativo, decimal o texto; AFP desconocida; las dos entradas a la vez o ninguna.
- Inverso: para varios sueldos, `calcular(inverso(líquido(s))) ≥ líquido(s)` y el sueldo base devuelto no es mayor que `s`.
- **Diez casos reales**: liquidaciones de sueldo revisadas por un contador, sin nombres ni RUT (solo montos y mes). Sin ellos, la herramienta queda `experimental` y no se promociona.

## Pendientes de confirmar antes de programar

1. **Comisiones AFP de diciembre 2026.** La lista de SP-COM no trae fecha y la tabla de "Infórmate y Decide" no se pudo leer. Necesito que abras https://spensiones.cl/infoafp, mires la tabla de "Cotizante" y me confirmes los siete porcentajes.
2. **10 % de pensión y 7 % de salud.** Son reglas conocidas del sistema, pero ninguna página oficial leída trae el porcentaje. SII-C19 menciona el artículo 16 del DL 3.500 (tope) y que la cotización de salud de pensionados es el 7 % de la pensión (artículo 85 del DL 3.500). Falta citar el artículo 17 del DL 3.500 para el 10 % y la norma del 7 % de los trabajadores antes de cargarlos.
3. **Base del impuesto: resuelto en parte.** SII-C19, que ahora sí se leyó, confirma que el artículo 42 N° 1 excluye de la base las "imposiciones obligatorias" de pensión, las cotizaciones de salud calculadas sobre el tope del artículo 16 del DL 3.500 y la cotización de cesantía del trabajador (0,6 %). Sigue sin resolverse: (a) si la comisión de la AFP también se rebaja (la circular habla solo de "imposiciones obligatorias") y (b) si la parte de salud sobre el 7 % (el plan de la isapre) se rebaja o no, porque la circular solo habla de "las cotizaciones que se destinen a financiar las prestaciones de salud, calculadas sobre el límite máximo imponible". Mientras tanto la comisión no se rebajaría y la salud adicional tampoco.
4. **UF para el tope: resuelto.** SII-C19 dice que el límite de la cesantía se mide con "su valor al último día del mes anterior al pago del aporte". Como las cotizaciones de un mes se pagan el mes siguiente (SP-TOPES: las de febrero hasta el 10 de marzo), equivale a la UF del último día del mes de la remuneración. Se aplica el mismo criterio al tope de AFP y salud, que es el del artículo 16 del DL 3.500; falta ver ese artículo.
5. **Cesantía en otros casos.** Contrato por obra o faena, y trabajadores con 11 años o más con el mismo empleador (puede dejar de cotizar): no se leyó ninguna fuente y quedan fuera. SII-C19 agrega que la Ley 19.728 excluye a los trabajadores de casa particular, los contratos de aprendizaje, los menores de 18 años y los pensionados; la herramienta tampoco los cubre.
6. **Tope de la gratificación.** El archivo actual dice que se mide con el ingreso mínimo vigente al 31 de diciembre del año; con eso en 2027 faltaría la cifra hasta que se publique. Decidir cuál ingreso mínimo usa el cálculo mensual.
7. **Tabla en UTM: resuelto.** Coincide con la del SII-C19. Falta solo confirmar que no cambió desde la Ley 21.210 (el SII la publica cada mes en pesos con la misma estructura).
8. **Revisión externa.** Diez liquidaciones reales con contador antes de quitar `experimental`.

## Fuera de alcance

Asignación familiar, anticipo de sueldo, APV, horas extra (ya existe `calcular_hora_extra`), trabajadores de casa particular, honorarios (ya existe `calcular_honorarios`), pensionados y trabajadores independientes.

## Qué cambia en la mantención

- Enero: topes imponibles en UF (y su corrección de febrero), ingreso mínimo, tabla del impuesto único.
- Cada mes: comisiones de las AFP.
