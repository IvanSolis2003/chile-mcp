#!/usr/bin/env bash
set -euo pipefail

raiz="$(cd "$(dirname "$0")/.." && pwd)"
salida="$raiz/docs/fuentes.md"
temporal="$(mktemp -d)"
trap 'rm -rf "$temporal"' EXIT

fuentes=(
  "Indicadores|https://mindicador.cl/api"
  "Feriados|https://apis.digital.gob.cl/fl/feriados/2026"
  "Territorio|https://apis.digital.gob.cl/dpa/regiones"
  "Farmacias de turno|https://midas.minsal.cl/farmacia_v2/WS/getLocalesTurnos.php"
  "Farmacias, todos los locales|https://midas.minsal.cl/farmacia_v2/WS/getLocales.php"
)

{
  echo "# Verificación de fuentes"
  echo
  echo "Generado con \`scripts/verify_sources.sh\` el $(date -u +%Y-%m-%dT%H:%M:%SZ) en \`$(uname -sm)\`."

  for fuente in "${fuentes[@]}"; do
    nombre="${fuente%%|*}"
    url="${fuente#*|}"
    : > "$temporal/cuerpo"
    medicion="$(curl -sS -L --max-time 10 -o "$temporal/cuerpo" -w '%{http_code} %{time_total}' "$url" 2> "$temporal/error" || true)"
    codigo="${medicion%% *}"
    tiempo="${medicion##* }"

    echo
    echo "## $nombre"
    echo
    echo "- URL: $url"
    echo "- Código HTTP: ${codigo:-000}"
    echo "- Tiempo: ${tiempo:-0} s"
    if [ -s "$temporal/error" ]; then
      echo "- Error: $(tr -d '\r' < "$temporal/error" | head -n 1)"
    fi
    echo
    echo '~~~text'
    head -c 400 "$temporal/cuerpo"
    echo
    echo '~~~'
  done

  echo
  if [ -f "$salida" ] && grep -q '^## Decisiones' "$salida"; then
    sed -n '/^## Decisiones/,$p' "$salida"
  else
    echo "## Decisiones"
    echo
    echo "- Indicadores: pendiente"
    echo "- Feriados: pendiente"
    echo "- Territorio: pendiente"
  fi
} > "$temporal/fuentes.md"

mkdir -p "$raiz/docs"
cp "$temporal/fuentes.md" "$salida"
echo "Resultado en $salida"
