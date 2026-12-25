# Fuentes externas para la v0.4

Estudio de tres fuentes candidatas: precios de bencina (CNE), códigos postales y datos básicos de empresas por RUT. **No se construye ninguna herramienta en esta etapa (CHM-23) y no se llamó a ninguna API con credenciales.** Cada fuente se evalúa con la misma ficha: URL, formato, credencial, límite, licencia, fecha del dato y prueba de siete días.

Regla del plan: se avanza solo con las fuentes que permitan republicar sus datos. Si una fuente no lo dice, se trata como "no permitido" hasta preguntarle a su dueño.

Estado de lectura (25-12-2026): las páginas se leyeron con un lector automático. ChileAtiende respondió 403 en las dos fichas pedidas, `apidocs.cne.cl` falló por certificado TLS y las condiciones de servicio de Correos de Chile quedaron detrás de un desafío anti-bot. Lo que no se pudo leer está marcado como "no verificado": no significa que la fuente no lo diga.

## Resumen

| Fuente | ¿Existe fuente oficial? | Credencial | ¿Se puede republicar? | Veredicto |
| --- | --- | --- | --- | --- |
| Bencina en Línea (CNE) | Sí, API con registro | Registro con nombre, correo y contraseña; el token no se pudo ver | No figura | **Candidata.** Falta leer su documentación y preguntar por la republicación |
| Códigos postales | Solo un buscador web de Correos de Chile; API solo para clientes | Credencial de cliente (API) | No figura | **Descartada por ahora** |
| Empresas por RUT | No se encontró consulta oficial sin captcha ni conjunto de datos abierto | No aplica | No figura | **Sin fuente.** Falta abrir Economía Abierta en un navegador |

## 1. Precios de combustibles (CNE, Bencina en Línea)

| Ficha | Dato |
| --- | --- |
| URL del portal | [precios en línea](https://www.cne.cl/precios-en-linea/) enlaza a http://www.bencinaenlinea.cl (no leída) |
| URL de la API | [api.cne.cl](https://api.cne.cl): "Api Combustibles". Dice "Acceso completo y gratuito a nuestro catalogo de datos" y trae datos de estaciones y precios de combustibles vehiculares, además de gas y parafina |
| Documentación | Enlazada a `apidocs.cne.cl`, que **no se pudo abrir** (error de certificado). `/swagger` y `/docs` dan 404 |
| Formato | No verificado. Un ejemplo no oficial de la comunidad sugiere rutas del tipo `api.cne.cl/v3/combustibles/{tipo}/estaciones` con un token por parámetro (no confirmado) |
| Credencial | Sí: [registro](https://api.cne.cl/register) con nombre, correo, contraseña y confirmación. No se envió el formulario. Cómo se obtiene el token: no verificado |
| Límite de uso | No figura en lo leído |
| Licencia o términos | No figura. El enlace "Políticas de Privacidad" de la página está vacío. Contacto indicado: soporteapi@cne.cl |
| Dato público | La [Resolución Exenta CNE N° 492, de 13-10-2023](https://www.cne.cl/wp-content/uploads/2023/10/Rex-CNE-N-492-2023_BEL-2.0.pdf) dice que, según el artículo 30 de la Ley de Protección del Consumidor, los precios de los combustibles en estaciones de servicio son información pública. Su artículo 8 autoriza a la CNE a difundirlos en su sitio web. No habla de reutilización ni de una API para terceros |
| Frecuencia del dato | Los operadores deben informar cada vez que el precio cambia y "de forma simultánea" (artículos 1 y 2). El artículo 12 dice que la CNE no responde por la veracidad de los precios |
| Combustibles | Gasolina 93, 95 y 97, kerosene, diésel, gas licuado vehicular y gas natural comprimido (artículo 4) |
| Fecha del dato | Cada precio debería traer su fecha de actualización; no se pudo verificar el campo |

**Qué decide.** Los precios son información pública, pero la fuente no declara una licencia de reutilización. Antes de publicar precios por una API propia hay que preguntarle a la CNE (soporteapi@cne.cl) si se pueden republicar y con qué crédito. Mientras tanto, la herramienta podría consultar bajo demanda y devolver el último dato con aviso, sin guardar una copia completa.

**Qué falta.** Leer `apidocs.cne.cl` desde un navegador; el registro y el token deben hacerse con tu correo y tu decisión (no los creo yo). El token iría solo en una variable de entorno en el servidor, nunca en el repositorio.

## 2. Códigos postales

| Ficha | Dato |
| --- | --- |
| URL | [Buscador de Correos de Chile](https://www.correos.cl/codigo-postal): formulario con comuna, calle y número. La ficha de ChileAtiende (892) respondió 403 |
| Formato | Página web. No hay descarga ni listado oficial por comuna en lo leído |
| API oficial | [developers.correos.cl](https://developers.correos.cl) ofrece una API v2 para clientes: regiones, comunas, sucursales, normalización de direcciones, tarifas y etiquetas. No se leyeron las secciones de comunas ni de normalización, así que no se sabe si devuelven el código postal |
| Credencial | La API pide un usuario y contraseña o un token que se solicita con un código de cliente. El buscador web no pide ingreso |
| Límite de uso | La API menciona errores por límite diario y por frecuencia de ejecución; los valores no figuran |
| Licencia o términos | No verificado: las condiciones de servicio y la política de privacidad de correos.cl están detrás de un desafío anti-bot. La política de developers.correos.cl solo trata datos personales |
| Fecha del dato | No figura |

**Qué decide.** No hay una fuente oficial abierta. Las alternativas que aparecen en una búsqueda son raspadores no oficiales (de licencia desconocida) y conjuntos de datos de terceros; uno de ellos advierte que los códigos de Chile aparecen truncados "por razones de derechos de autor". Automatizar el buscador de Correos contra sus términos no es una opción. **Se descarta hasta tener permiso de Correos de Chile.** Si más adelante hace falta, el camino es pedir autorización o una API, o agregar el dato como entrada que da la persona usuaria.

## 3. Datos básicos de empresas por RUT (solo personas jurídicas)

| Ficha | Dato |
| --- | --- |
| Conjunto de datos del Registro de Empresas y Sociedades (RES) | No se pudo ubicar. La búsqueda de datos.gob.cl dio 405 al lector automático y la lista de conjuntos se arma en el navegador. Los informes mensuales del Ministerio de Economía dicen que los datos están en economiaabierta.cl, sección "Registro de empresas y sociedades" (no abierta) |
| Licencia | Los términos de datos.gob.cl no se pudieron leer (la página solo trajo menús). Una guía de publicadores indica CC0 por defecto, pero no se confirmó para este conjunto |
| Consulta de situación tributaria de terceros (SII) | No se encontró la dirección real del servicio; no se verificó si exige captcha o ClaveÚnica. El plan prohíbe automatizar consultas protegidas y ClaveÚnica, así que **no se considera** |
| Formato, límite, fecha del dato | No verificados |

**Qué decide.** No hay hoy una fuente confirmada. El siguiente paso es manual: abrir economiaabierta.cl y datos.gob.cl en un navegador, buscar el conjunto del RES y anotar su dirección, formato, licencia, campos y fecha. La herramienta aceptaría solo RUT de personas jurídicas, rechazaría los de personas naturales y enmascararía el RUT en los registros.

## Prueba de siete días desde Oracle

No se ejecutó. Un script diario desde la instancia de Oracle contra cada fuente que pase los filtros, guardando solo código HTTP, tiempo de respuesta, cantidad de registros y fecha del dato más reciente, sin contenido personal. Requiere tu aprobación para usar la instancia y, en el caso de la CNE, el token que debes crear tú. Hoy ninguna fuente está lista para la prueba.

## Pendientes

1. Leer `apidocs.cne.cl` desde un navegador y registrar el token (tuyo) para la CNE.
2. Preguntar a la CNE (soporteapi@cne.cl) si se pueden republicar los precios. Enviar ese correo es decisión tuya.
3. Abrir economiaabierta.cl y datos.gob.cl para ubicar el conjunto del RES y su licencia.
4. Leer las condiciones de servicio de correos.cl desde un navegador si se quiere reabrir la fuente de códigos postales.
5. Cuando haya una fuente con licencia clara, programar la prueba de siete días y decidir con sus resultados.
