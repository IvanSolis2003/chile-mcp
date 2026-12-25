# Mantención

Los datos que cambian con el tiempo están en `data/`. Esta página dice qué revisar, cuándo y dónde. Cada parámetro de `data/normativa/` lleva su norma, su fuente y la fecha en que se verificó (`verificado_el`); el CI avisa cuando alguno lleva más de 180 días sin verificarse (`scripts/verificar_normativa.sh`).

## Calendario

| Cuándo | Qué revisar | Dónde |
| --- | --- | --- |
| Cada mes, cuando se publica el IPC (a comienzos del mes siguiente) | Que `reajustar_por_ipc` reconozca el mes nuevo y que el último mes disponible avance | Se alimenta solo del Banco Central; probar `POST /v1/ipc/reajustar` con el mes nuevo |
| Enero | Retención de honorarios del año, ingreso mínimo desde el 01-01, feriados del año siguiente, UTM de enero, escala del permiso de circulación y tasaciones fiscales | `data/normativa/honorarios.json`, `data/normativa/ingreso_minimo.json`, `data/normativa/permiso_circulacion.json`, `data/feriados/` |
| Mayo | Ingreso mínimo (el reajuste suele regir desde el 1 de mayo) | `data/normativa/ingreso_minimo.json` |
| Abril de 2028 | Cambio de la jornada a 40 horas, desde el 26-04-2028 | `data/normativa/jornada.json` ya lo trae; confirmar que no cambió el cronograma |
| Cada seis meses | Todas las fuentes de `data/normativa/`: abrir cada `fuente_url`, confirmar el valor y actualizar `verificado_el` | `data/normativa/*.json` |
| Cada año | Feriados del año siguiente, contrastados con una fuente oficial | `data/feriados/` |
| Cuando prt.cl o ChileAtiende cambien el calendario | Mes de revisión técnica por dígito de la patente | `data/normativa/revision_tecnica.json` |

## Qué se rompe si no se revisa

- Sin la tasa de honorarios del año, `calcular_honorarios` responde `PARAMETRO_NO_VIGENTE`; nunca estima.
- Sin el ingreso mínimo de la fecha, `calcular_gratificacion` responde `PARAMETRO_NO_VIGENTE`. Desde el 01-01-2027 no hay cifra cargada: el ingreso mínimo se reajusta por el IPC y no está publicado. No hay que cargar un valor hasta que exista la cifra oficial (el decreto sale a más tardar el 15-01-2027).
- Sin feriados del año, los días hábiles, los recordatorios con ajuste, el feriado proporcional y el finiquito responden `FECHA_FUERA_DE_RANGO`. Hoy hay datos de 2026 y 2027.
- Sin la escala del permiso de circulación para el año, `calcular_permiso_circulacion` responde `PARAMETRO_NO_VIGENTE`. La escala cargada parte de 2026 y la UTM de enero la entrega el Banco Central: si todavía no está publicada, también responde `PARAMETRO_NO_VIGENTE`.
- `consultar_mes_revision` usa el calendario de `data/normativa/revision_tecnica.json`; si cambia, la herramienta lo seguirá repitiendo hasta que se actualice el archivo.

## Cómo actualizar un parámetro

1. Abrir la `fuente_url` del parámetro y confirmar el valor y desde cuándo rige.
2. Si cambia, agregar un registro nuevo con `vigente_desde` (y cerrar el anterior con `vigente_hasta`) en vez de reemplazar el valor: así las fechas pasadas siguen calculándose con su valor de entonces.
3. Actualizar `verificado_el` y la `nota` si hay algo que aclarar.
4. Correr `cargo test --workspace --locked`: las pruebas de `normativa.rs` validan que cada serie esté ordenada, sin huecos ni traslapes y con norma y fuente.
5. Agregar o ajustar la prueba de los resultados que dependan del valor.

## Pendientes de revisión humana

- Contrastar los feriados de 2026 y 2027 con una fuente oficial.
- Contrastar con el texto vigente del Código del Trabajo los artículos que usan el feriado proporcional y el finiquito (67, 69, 73, 161, 163 y 172) y revisar si el proyecto de ley que elimina el tope de 330 días (Boletín 17.394-13) avanzó. Está explicado en [docs/finiquito.md](finiquito.md).
- Revisión de un contador o abogado laboral de `calcular_feriado_proporcional` y `calcular_finiquito`, antes de quitar su marca de experimentales.
- Resolver con el Ministerio de Salud si se pueden reutilizar los datos de farmacias de turno ([docs/farmacias-de-turno.md](farmacias-de-turno.md)).
- Comparar cinco autos del listado del SII con el permiso que calcula `calcular_permiso_circulacion`. El calendario de revisión técnica coincide con prt.cl; falta contrastarlo con la ficha de ChileAtiende, que responde 403 a lectores automáticos.
- Cuando se programe `calcular_sueldo_liquido` ([reglas](sueldo-liquido.md)): revisar cada enero los topes imponibles, el ingreso mínimo y la tabla del impuesto único, y cada mes las comisiones de las AFP.
- Las fuentes de bencina, códigos postales y empresas por RUT están estudiadas en [fuentes-v0.4.md](fuentes-v0.4.md); ninguna está lista.
