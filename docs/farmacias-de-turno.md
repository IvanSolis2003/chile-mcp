# Farmacias de turno: estudio de la fuente

Estado: **en medición**. Esta etapa solo investiga la fuente; no hay ninguna herramienta programada. Se decide después de siete días de mediciones.

## La fuente

Los servicios que usa el buscador oficial del Ministerio de Salud ("Busca tu farmacia"):

| Servicio | Qué entrega |
| --- | --- |
| `https://midas.minsal.cl/farmacia_v2/WS/getLocalesTurnos.php` | Locales de turno y de urgencia (24 horas), de todo el país |
| `https://midas.minsal.cl/farmacia_v2/WS/getLocales.php` | Todos los locales de farmacia, con su horario normal |

Ambos responden JSON sin clave ni registro. Campos: `fecha`, `local_id`, `local_nombre`, `comuna_nombre`, `local_direccion`, `funcionamiento_hora_apertura`, `funcionamiento_hora_cierre`, `local_telefono`, `local_lat`, `local_lng`, `funcionamiento_dia`, `fk_region`, `fk_comuna`.

El buscador de la Seremi de Salud del Maule (`seremienlinea.minsal.cl`) es el mismo sistema del Ministerio con otra interfaz. Tiene su propio servicio, `mfarmacias/mapa.php`, que entrega las fechas de turno disponibles (`func=fechas`) y los locales de un sector (`func=sector`).

## Primera medición (24-12-2026, 20:10, desde un equipo en Chile)

| Servicio | HTTP | Segundos | Registros | Fechas de los datos |
| --- | --- | --- | --- | --- |
| getLocalesTurnos | 200 | 3,5 | 283 | 214 del 24-12-2026 y 69 del 01-07-2026 |
| getLocales | 200 | 0,4 | 1.902 | todos del 24-12-2026 |

Talca: 2 locales de turno hoy (La Esperanza N° 1 y Farmamed), 1 local de urgencia de 24 horas (Cruz Verde, 1 Sur 1501) y 45 locales en total. El buscador de la Seremi muestra los mismos tres.

### Lo que se encontró

- **Los registros del 01-07-2026 no son turnos viejos.** Los 69 son locales abiertos las 24 horas ("urgencia"), con una fecha de registro fija. Si una herramienta exigiera que `fecha` sea hoy, los descartaría; si no mirara la fecha, podría tomar un turno de otro día como vigente. Hay que separar "turno de hoy" de "urgencia 24 horas".
- **El buscador oficial solo ofrece tres días** de turno: hoy y los dos siguientes (24, 25 y 26 de diciembre). Antes y después no hay datos.
- **El teléfono falta en casi la mitad:** 152 de 283 locales de turno traen un teléfono válido. El plan exige entregar siempre el teléfono del local.
- **Horarios que cruzan la medianoche:** hay turnos de `09:00:00` a `08:59:00`, es decir, hasta la mañana siguiente.
- En `getLocales.php` la fecha es la del día de la consulta (formato `24-12-26`), no la de un turno.

## Condiciones de uso

No se encontró ninguna licencia ni condiciones de reutilización para estos servicios:

- La página del Ministerio ([farmacias de turno](https://www.minsal.cl/farmacias-de-turno/)) y su política de privacidad no mencionan reutilización ni API.
- No se pudo leer la ficha de ChileAtiende (responde 403) ni el sitio `farmanet.minsal.cl` (no existe).
- El conjunto no aparece en `datos.gob.cl` en lo que se pudo leer; no se pudo revisar su catálogo completo.
- Las páginas del buscador de la Seremi marcan `ROBOTS: NONE` y `GOOGLEBOT: NOARCHIVE`.

Sin una autorización o licencia explícita, **no se debe republicar ni guardar el listado**. Una herramienta que consulte el servicio en el momento de la pregunta y entregue solo la comuna pedida es menos riesgosa, pero igual conviene escribir al Ministerio (oirs.minsal.cl) para preguntar si está permitido. La decisión es de quien opera el servicio.

## Medición diaria

El workflow `.github/workflows/farmacias.yml` ejecuta `scripts/medir_farmacias.cjs` una vez al día (11:30 UTC, 08:30 en Chile en verano) y guarda un JSON por día como artefacto, con el resumen en la ejecución. Registra:

- código HTTP, tiempo y cantidad de bytes de cada servicio;
- fechas de los datos y cuántos registros hay de cada una;
- cantidad de locales, locales de turno de otro día y cuántos de ellos son de 24 horas;
- locales con teléfono válido;
- locales de Talca (nombre, dirección, horario, teléfono) y si el buscador de la Seremi muestra los mismos;
- las fechas de turno que ofrece el buscador de la Seremi.

Mide desde un servidor de GitHub, no desde Oracle. Deja de medir después del 08-01-2027 y el workflow se borra al cerrar la etapa.

## Criterio de decisión

Se propone `buscar_farmacia_turno` (comuna y fecha) **solo si** durante los siete días: responde todos los días, trae datos con la fecha de ese día y los locales de Talca coinciden con el buscador de la Seremi. Además hay que resolver la licencia. Si no se cumple, se documenta el resultado y se cierra la etapa.

**Límite de la comparación con la Seremi:** el buscador de la Seremi usa los mismos datos del Ministerio, así que coincidir con él no demuestra que el listado sea correcto. Una verificación independiente sería llamar a los locales de turno de Talca y confirmar que estén abiertos.

## Si se construyera

- Nunca mostrar datos de otro día como vigentes; separar el turno del día de la urgencia 24 horas, que se declara como tal.
- Si la fuente cae, no entregar el último listado: responder `FUENTE_NO_DISPONIBLE`.
- Indicar siempre la hora de consulta, el teléfono (o que no está informado) y que conviene llamar antes de ir.
- Los turnos son semestrales y el buscador de la Seremi solo muestra tres días.

## Resultados diarios

| Día | HTTP turnos | Seg. | Registros | Datos de hoy | Talca de turno | Teléfono | Coincide Seremi |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 24-12-2026 (manual) | 200 | 3,5 | 283 | 214 | 2 (+1 de urgencia) | 152 de 283 | sí |
