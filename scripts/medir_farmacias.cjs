const fs = require("node:fs");
const path = require("node:path");

const MINSAL = "https://midas.minsal.cl/farmacia_v2/WS";
const SEREMI = "https://seremienlinea.minsal.cl/asdigital/mfarmacias/mapa.php";
const REGION_MAULE = "9";
const COMUNA = "TALCA";
const LIMITE_MS = 60000;

function ahoraEnChile() {
  const partes = new Intl.DateTimeFormat("en-CA", {
    timeZone: "America/Santiago",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  }).formatToParts(new Date());
  const valor = (tipo) => partes.find((parte) => parte.type === tipo).value;
  return {
    fecha: `${valor("year")}-${valor("month")}-${valor("day")}`,
    hora: `${valor("hour")}:${valor("minute")}:${valor("second")}`,
  };
}

function normalizarFecha(texto) {
  const iso = /^(\d{4})-(\d{2})-(\d{2})$/.exec(texto ?? "");
  if (iso) return texto;
  const corta = /^(\d{2})-(\d{2})-(\d{2})$/.exec(texto ?? "");
  return corta ? `20${corta[3]}-${corta[2]}-${corta[1]}` : String(texto);
}

async function pedir(url, cuerpo) {
  const inicio = performance.now();
  try {
    const respuesta = await fetch(url, {
      method: cuerpo ? "POST" : "GET",
      headers: cuerpo ? { "content-type": "application/x-www-form-urlencoded" } : {},
      body: cuerpo ? new URLSearchParams(cuerpo) : undefined,
      signal: AbortSignal.timeout(LIMITE_MS),
    });
    const texto = await respuesta.text();
    return {
      codigo: respuesta.status,
      segundos: Number(((performance.now() - inicio) / 1000).toFixed(2)),
      bytes: Buffer.byteLength(texto),
      texto,
    };
  } catch (error) {
    return {
      codigo: 0,
      segundos: Number(((performance.now() - inicio) / 1000).toFixed(2)),
      bytes: 0,
      texto: "",
      error: String(error.name ?? error),
    };
  }
}

function leerJson(texto) {
  try {
    return JSON.parse(texto);
  } catch {
    return null;
  }
}

function telefonoValido(texto) {
  return String(texto ?? "").replace(/\D/g, "").length >= 9;
}

function es24Horas(local) {
  return (
    local.funcionamiento_hora_apertura === "00:00:00" &&
    local.funcionamiento_hora_cierre === "23:59:00"
  );
}

function coordenada(lat, lng) {
  return `${Number(lat).toFixed(4)},${Number(lng).toFixed(4)}`;
}

function resumirTurnos(medicion, hoy) {
  const datos = leerJson(medicion.texto);
  if (!Array.isArray(datos)) return { ...sinTexto(medicion), registros: null };
  const porFecha = {};
  for (const local of datos) {
    const fecha = normalizarFecha(local.fecha);
    porFecha[fecha] = (porFecha[fecha] ?? 0) + 1;
  }
  const deHoy = datos.filter((local) => normalizarFecha(local.fecha) === hoy);
  const deOtroDia = datos.filter((local) => normalizarFecha(local.fecha) !== hoy);
  const talca = datos.filter((local) => String(local.comuna_nombre).toUpperCase() === COMUNA);
  return {
    ...sinTexto(medicion),
    registros: datos.length,
    por_fecha: porFecha,
    de_hoy: deHoy.length,
    de_otro_dia: deOtroDia.length,
    de_otro_dia_24_horas: deOtroDia.filter(es24Horas).length,
    con_telefono: datos.filter((local) => telefonoValido(local.local_telefono)).length,
    talca: talca.map((local) => ({
      nombre: local.local_nombre,
      direccion: local.local_direccion,
      fecha: normalizarFecha(local.fecha),
      horario: `${local.funcionamiento_hora_apertura}-${local.funcionamiento_hora_cierre}`,
      telefono: telefonoValido(local.local_telefono) ? local.local_telefono : null,
      coordenada: coordenada(local.local_lat, local.local_lng),
    })),
  };
}

function resumirLocales(medicion) {
  const datos = leerJson(medicion.texto);
  if (!Array.isArray(datos)) return { ...sinTexto(medicion), registros: null };
  const porFecha = {};
  for (const local of datos) {
    const fecha = normalizarFecha(local.fecha);
    porFecha[fecha] = (porFecha[fecha] ?? 0) + 1;
  }
  return {
    ...sinTexto(medicion),
    registros: datos.length,
    por_fecha: porFecha,
    talca: datos.filter((local) => String(local.comuna_nombre).toUpperCase() === COMUNA).length,
  };
}

function sinTexto({ codigo, segundos, bytes, error }) {
  return { codigo, segundos, bytes, ...(error ? { error } : {}) };
}

async function resumirSeremi(hoy, hora, talcaDelMinsal) {
  const fechas = await pedir(SEREMI, { func: "fechas" });
  const lista = leerJson(fechas.texto)?.respuesta;
  const sector = await pedir(SEREMI, {
    func: "sector",
    filtro: "turnos",
    fecha: hoy,
    region: REGION_MAULE,
    lat: "-35.43",
    lng: "-71.66",
    latMin: "-35.53",
    latMax: "-35.33",
    lngMin: "-71.76",
    lngMax: "-71.56",
    hora,
  });
  const locales = leerJson(sector.texto)?.respuesta?.locales;
  const delBuscador = Array.isArray(locales)
    ? locales.map((local) => coordenada(local.lt, local.lg)).sort()
    : null;
  const delMinsal = talcaDelMinsal.map((local) => local.coordenada).sort();
  return {
    fechas: { ...sinTexto(fechas), disponibles: lista ? Object.keys(lista) : null },
    sector: { ...sinTexto(sector), locales_talca: delBuscador ? delBuscador.length : null },
    coincide_con_el_servicio_del_minsal:
      delBuscador === null ? null : JSON.stringify(delBuscador) === JSON.stringify(delMinsal),
  };
}

async function main() {
  const salida = process.argv[2] ?? ".";
  const { fecha: hoy, hora } = ahoraEnChile();
  const turnosMedicion = await pedir(`${MINSAL}/getLocalesTurnos.php`);
  const localesMedicion = await pedir(`${MINSAL}/getLocales.php`);
  const turnos = resumirTurnos(turnosMedicion, hoy);
  const registro = {
    medido_en: new Date().toISOString(),
    fecha_en_chile: hoy,
    hora_en_chile: hora,
    turnos,
    locales: resumirLocales(localesMedicion),
    buscador_seremi: await resumirSeremi(
      hoy,
      hora,
      (turnos.talca ?? []).filter((local) => local.fecha === hoy || local.horario === "00:00:00-23:59:00"),
    ),
  };
  fs.mkdirSync(salida, { recursive: true });
  const archivo = path.join(salida, `farmacias-${hoy}.json`);
  fs.writeFileSync(archivo, `${JSON.stringify(registro, null, 2)}\n`);

  const talcaDeHoy = (turnos.talca ?? []).filter((local) => local.fecha === hoy);
  const lineas = [
    `### Farmacias de turno, ${hoy} ${hora} (hora de Chile)`,
    "",
    "| Servicio | HTTP | Segundos | Registros | Fechas de los datos |",
    "| --- | --- | --- | --- | --- |",
    `| getLocalesTurnos | ${turnos.codigo} | ${turnos.segundos} | ${turnos.registros} | ${JSON.stringify(turnos.por_fecha)} |`,
    `| getLocales | ${registro.locales.codigo} | ${registro.locales.segundos} | ${registro.locales.registros} | ${JSON.stringify(registro.locales.por_fecha)} |`,
    "",
    `- Turnos de otro día: ${turnos.de_otro_dia}, de ellos 24 horas: ${turnos.de_otro_dia_24_horas}.`,
    `- Locales de turno con teléfono válido: ${turnos.con_telefono} de ${turnos.registros}.`,
    `- Talca: ${talcaDeHoy.length} de turno hoy, ${registro.locales.talca} locales en total.`,
    `- Buscador de la Seremi: fechas ${JSON.stringify(registro.buscador_seremi.fechas.disponibles)}; Talca ${registro.buscador_seremi.sector.locales_talca}; coincide con el servicio del Minsal: ${registro.buscador_seremi.coincide_con_el_servicio_del_minsal}.`,
  ];
  console.log(lineas.join("\n"));
  if (process.env.GITHUB_STEP_SUMMARY) {
    fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${lineas.join("\n")}\n`);
  }
}

main().catch((error) => {
  console.error(String(error));
  process.exit(1);
});
