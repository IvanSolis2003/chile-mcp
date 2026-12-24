#!/usr/bin/env bash
set -euo pipefail

raiz="$(cd "$(dirname "$0")/.." && pwd)"
limite_dias=180
ahora="$(date -u +%s)"

for archivo in "$raiz"/data/normativa/*.json; do
  while read -r fecha; do
    dias=$(( (ahora - $(date -u -d "$fecha" +%s)) / 86400 ))
    if [ "$dias" -gt "$limite_dias" ]; then
      echo "::warning file=${archivo#"$raiz"/}::Parámetro sin verificar hace $dias días (verificado_el $fecha)"
    fi
  done < <(grep -Eo '"verificado_el": *"[0-9]{4}-[0-9]{2}-[0-9]{2}"' "$archivo" | grep -Eo '[0-9]{4}-[0-9]{2}-[0-9]{2}')
done
