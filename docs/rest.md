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
| `POST /v1/ipc/reajustar` | cuerpo JSON: `monto`, `mes_inicial`, `mes_final` (`AAAA-MM`) |
| `POST /v1/gratificacion/calcular` | cuerpo JSON: `remuneraciones_anuales` y `anio`, o `remuneracion_mensual` y `fecha` |
| `POST /v1/recordatorios/crear` | cuerpo JSON: `titulo`, `fecha`, `dias_aviso`, `ajuste`, `descripcion` opcional |
| `POST /v1/feriado-proporcional/calcular` | cuerpo JSON: `fecha_termino`, `meses`, `dias`, `remuneracion_diaria`, `dias_feriado_anual` y `feriado_pendiente` opcionales |
| `POST /v1/finiquito/calcular` | cuerpo JSON: ver [docs/finiquito.md](finiquito.md) |
| `POST /v1/permiso-circulacion/calcular` | cuerpo JSON: `tasacion_fiscal` y `anio` |
| `GET /v1/revision-tecnica/mes` | `ultimo_digito` y `fecha` opcional |
| `POST /v1/montos/en-palabras` | cuerpo JSON: `monto` y `moneda` opcional |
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

`reajustar_por_ipc` devuelve `monto_reajustado`, `diferencia`, `variacion_porcentual`, `indice_inicial`, `indice_final` y el `desglose`. Usa el índice general del IPC (base anual 2023 = 100, serie empalmada `F074.IPC.IND.Z.EP23.C.M` del Banco Central, publicada por el INE), no la suma de las variaciones mensuales. La variación se redondea a un decimal, como la publica el INE, y con ese valor se reajusta el monto. Los índices se guardan 24 horas en memoria y quedan respaldados en SQLite: si el Banco Central no responde se entrega el último valor guardado con un `aviso`. Si el mes final aún no se publica, responde `IPC_NO_PUBLICADO` e indica el último mes disponible. Como el IPC de un mes sale a comienzos del mes siguiente, hoy el último disponible es noviembre de 2026.

`calcular_gratificacion` cubre solo la modalidad del artículo 50 del Código del Trabajo: el menor valor entre el 25 % de lo devengado y 4,75 ingresos mínimos. Hay dos modalidades, que no se pueden combinar:

- **Anual** (`remuneraciones_anuales` y `anio`): usa el ingreso mínimo vigente al 31 de diciembre del año, como indica la Dirección del Trabajo. Respuesta con `oficial: true`.
- **Mensual de referencia** (`remuneracion_mensual` y `fecha`): **no es un valor oficial**. La Dirección del Trabajo no publica una cuota mensual; el tope es el anual dividido en 12 y el monto es un anticipo que puede requerir ajuste al cierre del año. Respuesta con `oficial: false`. Usa el ingreso mínimo vigente en la `fecha` indicada.

La respuesta trae `gratificacion`, `tope`, `tope_aplicado` (`true` si el 25 % superó el tope), el ingreso mínimo usado y el `desglose`. Los resultados se redondean al peso más cercano; algunas publicaciones truncan el tope mensual y pueden diferir en un peso. Sin ingreso mínimo cargado para la fecha (por ejemplo, desde 2027 hasta que exista la cifra oficial) responde `PARAMETRO_NO_VIGENTE`.

## Recordatorios

`crear_recordatorio` genera un evento de calendario en formato iCalendar (RFC 5545) para un vencimiento. No guarda ni envía nada: el contenido va en `contenido_ics` y quien llama lo importa en su calendario o lo manda por correo (por ejemplo, desde n8n). Usa `POST` porque el título y la descripción pueden ser privados; el servidor no los registra.

```
curl -X POST -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"titulo": "Pagar IVA", "fecha": "2026-12-25", "dias_aviso": 3, "ajuste": "habil_anterior"}' \
  "http://127.0.0.1:8080/v1/recordatorios/crear"
```

- `ajuste`: `ninguno` deja la fecha tal cual, sin consultar feriados; `habil_anterior` y `habil_siguiente` mueven una fecha que cae en fin de semana o feriado nacional al día hábil más cercano (calendario de lunes a viernes). `motivo_del_ajuste` indica `fin_de_semana` o `feriado`, y no aparece si la fecha no se movió. Si no hay datos de feriados para el año de la fecha, un ajuste responde `FECHA_FUERA_DE_RANGO`.
- El evento es de día completo en `fecha_final`. La alarma suena a las 09:00 hora local de `fecha_aviso`, que son `dias_aviso` días corridos antes.
- El identificador del evento (`UID`) sale del título y de la fecha original, así que importar el mismo evento otra vez lo actualiza en vez de duplicarlo.
- El texto se escapa (comas, punto y coma, barras y saltos de línea) y las líneas se pliegan a 75 octetos, como pide la RFC 5545. El título admite 200 caracteres y la descripción 2000.

## Feriado proporcional y finiquito (experimentales)

`calcular_feriado_proporcional` y `calcular_finiquito` siguen las reglas de [docs/finiquito.md](finiquito.md), con la fuente de cada una. Responden `experimental: true` y siguen así hasta que un contador o abogado laboral las revise. Usan `POST`; el servidor no registra los montos.

```
curl -X POST -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"fecha_termino": "2026-12-01", "meses": 3, "dias": 0, "remuneracion_diaria": 30000}' \
  "http://127.0.0.1:8080/v1/feriado-proporcional/calcular"
```

- Feriado proporcional: devuelve `dias_habiles`, `dias_inhabiles`, `dias_a_indemnizar` (con dos decimales) y `monto`, que se calcula con los días exactos y se redondea una sola vez al peso.
- Finiquito: solo término por necesidades de la empresa. Exige `fecha_inicio`, `fecha_termino`, `fecha_pago`, `base_indemnizatoria`, `aviso_30_dias`, `causal`, `tipo_contrato`, `trabajadora_casa_particular` e `indemnizacion_pactada`; `feriado` y `remuneraciones_pendientes` son opcionales. Devuelve cada componente por separado (`indemnizacion_anios_servicio`, `indemnizacion_aviso_previo`, `feriado`, `remuneraciones_pendientes`) y el `total`, la UF usada y el `desglose`.
- La UF es la del último día del mes anterior a `fecha_pago`, que sale del Banco Central. Si no está disponible responde `FUENTE_NO_DISPONIBLE`.
- Rechaza con `PARAMETRO_INVALIDO` las otras causales, los contratos anteriores al 14-08-1981, las trabajadoras de casa particular, la obra o faena y los topes pactados; sin feriados cargados para las fechas responde `FECHA_FUERA_DE_RANGO`.

## Vehículos

`calcular_permiso_circulacion` calcula el permiso de un vehículo liviano usado con la escala del SII, que es progresiva y acumulativa: cada tasa se aplica solo a la parte de la tasación fiscal que cae en su tramo (1 % hasta 60 UTM, 2 % hasta 120, 3 % hasta 250, 4 % hasta 400 y 4,5 % sobre 400), con la UTM de enero del año y un mínimo de media UTM. La escala está en `data/normativa/permiso_circulacion.json`. Usa `POST`.

```
curl -X POST -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"tasacion_fiscal": 8000000, "anio": 2026}' \
  "http://127.0.0.1:8080/v1/permiso-circulacion/calcular"
```

- Devuelve `permiso`, `tasacion_en_utm`, la `utm` usada (valor, fecha y fuente), `minimo_aplicado` y el `desglose` con cada tramo. Con la UTM de enero de 2026 ($69.751), una tasación de $8.000.000 da $118.149.
- El redondeo al peso más cercano se aplica solo al final y es una convención propia: el SII no declara la regla.
- Si la UTM de enero aún no está publicada, o no hay escala verificada para el año (hay desde 2026), responde `PARAMETRO_NO_VIGENTE`; si el Banco Central no responde, `FUENTE_NO_DISPONIBLE`.
- No cubre vehículos nuevos, pesados, eléctricos o híbridos con beneficio, liberación aduanera ni pagos atrasados. La tasación fiscal se consulta en el SII.

`consultar_mes_revision` entrega el mes de la revisión técnica según el último dígito de la patente (9 enero, 0 febrero, 1 abril, 2 mayo, 3 junio, 4 julio, 5 agosto, 6 septiembre, 7 octubre y 8 noviembre; marzo y diciembre no tienen dígito) y el próximo turno desde `fecha`, que por defecto es hoy en Chile. Solo recibe el último dígito: nunca pidas ni envíes la patente completa.

- La respuesta trae `mes`, `nombre_mes`, `en_el_mes_asignado`, `proximo_turno_desde`, `proximo_turno_hasta` y un `aviso`: manda la fecha de vencimiento del certificado vigente.
- El calendario coincide con el calendario anual de dígitos de prt.cl (página con la leyenda «Contenido actualizado el 08/02/2012»); la ficha de ChileAtiende respondió 403 a clientes automáticos y no se pudo leer.
- No consulta el estado de la revisión ni el propietario de ningún vehículo.

## Monto en palabras

`monto_en_palabras` escribe un monto entero en español de Chile, con los números en apócope: 1 es «un peso», 21 «veintiún pesos», 101 «ciento un pesos», 21.000 «veintiún mil pesos», 1.000.000 «un millón de pesos» y 1.000.000.000 «mil millones de pesos». Acepta de 1 a 999.999.999.999 en `CLP` (por defecto), `USD` o `EUR`. Usa `POST` porque el monto puede ser privado; el servidor no lo registra.

```
curl -X POST -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"monto": 1521000}' \
  "http://127.0.0.1:8080/v1/montos/en-palabras"
```

- Devuelve `monto`, `moneda` y `texto`. La conversión es local, sin fuentes externas, así que no depende del Banco Central.
- No escribe decimales ni centavos, ni UF ni UTM (que son femeninas y exigen otra concordancia). Un monto fuera del rango, con decimales o con otra moneda responde `PARAMETRO_INVALIDO`.
- Es una conversión de texto, no un documento legal.

## Errores

El cuerpo es `{"codigo", "mensaje"}`.

| Código | Estado HTTP |
| --- | --- |
| `PARAMETRO_INVALIDO`, `RUT_INVALIDO` | 400 |
| `NO_AUTORIZADO` | 401 |
| `FECHA_FUERA_DE_RANGO`, `PARAMETRO_NO_VIGENTE`, `IPC_NO_PUBLICADO` | 404 |
| `LIMITE_EXCEDIDO` | 429 |
| `DATOS_INVALIDOS` | 500 |
| `FUENTE_NO_DISPONIBLE` | 503 |

## En n8n

El nodo **HTTP Request** usa `http://chile-mcp:8080/v1/...` con una credencial Bearer Auth que tenga el mismo token.
