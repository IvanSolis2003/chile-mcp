#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

raiz="$(cd "$(dirname "$0")/.." && pwd)"
salida="$raiz/data/territorio.json"
temporal="$(mktemp -d)"
trap 'rm -rf "$temporal"' EXIT

command -v xls2csv > /dev/null || { echo "falta xls2csv (paquete catdoc)" >&2; exit 1; }

curl -fsSL --max-time 60 -o "$temporal/cut.xls" \
  "https://www.subdere.gov.cl/sites/default/files/documentos/CUT_2018_v04.xls"
xls2csv -d utf-8 -s cp1252 "$temporal/cut.xls" | tr -d '\r\f' | tail -n +2 > "$temporal/cut.csv"

consulta='SELECT ?codigo ?coord ?nombre WHERE {
  { ?i wdt:P6929 ?codigo } UNION { VALUES (?i ?codigo) { (wd:Q56120 "06115") (wd:Q16921 "06204") } }
  ?i wdt:P625 ?coord .
  OPTIONAL { ?i rdfs:label ?nombre FILTER(LANG(?nombre) = "es") }
  FILTER(STRLEN(?codigo) = 5)
}'
curl -fsSL --max-time 90 -G "https://query.wikidata.org/sparql" -H "Accept: text/csv" \
  -A "generador-de-datos/1.0" --data-urlencode "query=$consulta" |
  tr -d '\r' | tail -n +2 | sort > "$temporal/wikidata.csv"

awk -v coordenadas="$temporal/wikidata.csv" '
function simple(texto) {
  gsub(/Á|á/, "a", texto); gsub(/É|é/, "e", texto); gsub(/Í|í/, "i", texto)
  gsub(/Ó|ó/, "o", texto); gsub(/Ú|ú|Ü|ü/, "u", texto); gsub(/Ñ|ñ/, "n", texto)
  return tolower(texto)
}
function agregar(codigo, nombre, tipo, padre, lat, lng, alias) {
  return sprintf("    {\"codigo\": \"%s\", \"nombre\": \"%s\", \"tipo\": \"%s\", \"codigo_padre\": %s, \"lat\": %s, \"lng\": %s, \"alias\": [%s]}", \
    codigo, nombre, tipo, padre, lat, lng, alias)
}
BEGIN {
  while ((getline linea < coordenadas) > 0) {
    split(linea, campo, ",")
    if (campo[1] in punto) continue
    punto[campo[1]] = campo[2]
    otro[campo[1]] = campo[3]
  }
  FS = "\",\""
}
{
  sub(/^"/, ""); sub(/"$/, "")
  if ($6 !~ /^[0-9][0-9][0-9][0-9][0-9]$/) next
  if (!($1 in region)) {
    region[$1] = 1
    regiones[++r] = agregar($1, $2, "region", "null", "null", "null", "\"" $3 "\"")
  }
  if (!($4 in provincia)) {
    provincia[$4] = 1
    provincias[++p] = agregar($4, $5, "provincia", "\"" $1 "\"", "null", "null", "")
  }
  lat = "null"; lng = "null"; alias = ""
  if ($6 in punto) {
    gsub(/Point\(|\)/, "", punto[$6])
    split(punto[$6], par, " ")
    lng = sprintf("%.5f", par[1]); lat = sprintf("%.5f", par[2])
    nombre = otro[$6]
    sub(/^Comuna de /, "", nombre)
    if (nombre != "" && simple(nombre) != simple($7)) alias = "\"" nombre "\""
  }
  comunas[++c] = agregar($6, $7, "comuna", "\"" $4 "\"", lat, lng, alias)
}
END {
  total = r + p + c
  print "{"
  print "  \"fuente\": \"SUBDERE, Códigos Únicos Territoriales 2018; coordenadas de Wikidata (CC0)\","
  print "  \"territorios\": ["
  for (i = 1; i <= r; i++) print regiones[i] (++n < total ? "," : "")
  for (i = 1; i <= p; i++) print provincias[i] (++n < total ? "," : "")
  for (i = 1; i <= c; i++) print comunas[i] (++n < total ? "," : "")
  print "  ]"
  print "}"
}' "$temporal/cut.csv" > "$temporal/territorio.json"

contar() { grep -c "\"tipo\": \"$1\"" "$temporal/territorio.json" || true; }
regiones="$(contar region)"
provincias="$(contar provincia)"
comunas="$(contar comuna)"
sin_coordenadas="$(grep '"tipo": "comuna"' "$temporal/territorio.json" | grep -c '"lat": null' || true)"
echo "regiones=$regiones provincias=$provincias comunas=$comunas sin_coordenadas=$sin_coordenadas"

if [ "$regiones" != 16 ] || [ "$provincias" != 56 ] || [ "$comunas" != 346 ] || [ "$sin_coordenadas" != 0 ]; then
  echo "los datos no cuadran: no se modificó $salida" >&2
  exit 1
fi

mkdir -p "$raiz/data"
cp "$temporal/territorio.json" "$salida"
echo "Resultado en $salida"
