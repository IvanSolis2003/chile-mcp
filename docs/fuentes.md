# Verificación de fuentes

Generado con `scripts/verify_sources.sh` el 2026-12-08T19:14:31Z en `Linux x86_64`.

## Indicadores

- URL: https://mindicador.cl/api
- Código HTTP: 500
- Tiempo: 0.642418 s

~~~text
<html>
<head><title>500 Internal Server Error</title></head>
<body bgcolor="white">
<center><h1>500 Internal Server Error</h1></center>
<hr><center>nginx</center>
</body>
</html>

~~~

## Feriados

- URL: https://apis.digital.gob.cl/fl/feriados/2026
- Código HTTP: 000
- Tiempo: 0.034112 s
- Error: curl: (6) Could not resolve host: apis.digital.gob.cl

~~~text

~~~

## Territorio

- URL: https://apis.digital.gob.cl/dpa/regiones
- Código HTTP: 000
- Tiempo: 0.001287 s
- Error: curl: (6) Could not resolve host: apis.digital.gob.cl

~~~text

~~~

## Decisiones

- Indicadores: plan B. La fuente principal pasa a ser la API BDE del Banco Central, que pide cuenta y token. El 2026-12-08 entregó UF, UTM, dólar, euro e IPC con token desde el equipo de desarrollo; el 2026-12-10 respondió con token desde la instancia. El token va en la variable `BDE_TOKEN` y dura un año. `mindicador.cl` respondió HTTP 500.
- Feriados: plan B. Datos propios en `data/feriados/`, tomados de feriados.cl y contrastados el 2026-12-08 con api.boostr.cl, api.roison.cl y date.nager.at, que coinciden en todas las fechas. Ninguna es oficial: cada año se revisa a mano contra el calendario oficial antes de publicarlo. Solo incluye feriados nacionales; quedan fuera el 7 de junio (Arica y Parinacota) y el 20 de agosto (Chillán y Chillán Viejo). Para comparar con una API en vivo: `cargo test -p chile-providers --test feriados_en_vivo -- --ignored`. `apis.digital.gob.cl` no existe en DNS.
- Territorio: plan B. `data/territorio.json` se genera con `scripts/generate_territorio.sh` (requiere `curl` y `xls2csv`). Códigos y nombres salen de la planilla oficial [CUT 2018 de SUBDERE](https://www.subdere.gov.cl/sites/default/files/documentos/CUT_2018_v04.xls); las coordenadas y los nombres de uso común, de [Wikidata](https://www.wikidata.org/) (CC0). Las coordenadas son un punto de referencia de cada comuna, no oficial. `apis.digital.gob.cl` no existe en DNS.
