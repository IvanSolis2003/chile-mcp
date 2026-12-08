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

- Indicadores: plan B. La fuente principal pasa a ser la API BDE del Banco Central, que pide cuenta y token. El 2026-12-08 entregó UF, UTM, dólar, euro e IPC con token desde el equipo de desarrollo; falta probarla con token desde la instancia. El token va en la variable `BDE_TOKEN` y dura un año. `mindicador.cl` respondió HTTP 500.
- Feriados: plan B. Datos propios versionados en el repositorio y contrastados con el calendario oficial. `apis.digital.gob.cl` no existe en DNS.
- Territorio: plan B. Datos propios versionados en el repositorio a partir de los códigos territoriales de SUBDERE. `apis.digital.gob.cl` no existe en DNS.
