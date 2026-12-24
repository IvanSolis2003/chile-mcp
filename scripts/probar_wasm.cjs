const fs = require("node:fs");
const path = require("node:path");

const paquete = process.argv[2];
if (!paquete) {
  console.error("uso: node scripts/probar_wasm.cjs <carpeta del paquete nodejs>");
  process.exit(2);
}

const wasm = require(path.resolve(paquete, "chile_wasm.js"));
const bateria = JSON.parse(
  fs.readFileSync(path.join(__dirname, "..", "pruebas", "casos.json"), "utf8"),
);

function porRuta(valor, ruta) {
  return ruta.split(".").reduce((actual, parte) => (actual == null ? undefined : actual[parte]), valor);
}

let fallos = 0;
for (const caso of bateria.casos) {
  const salida = JSON.parse(wasm[caso.herramienta](JSON.stringify(caso.entrada), bateria.ahora));
  const problemas = [];
  if (caso.error) {
    if (salida.codigo !== caso.error) {
      problemas.push(`se esperaba el error ${caso.error} y llegó ${JSON.stringify(salida)}`);
    }
    if (typeof salida.mensaje !== "string") {
      problemas.push("el error no trae mensaje");
    }
  } else {
    if (salida.codigo !== undefined) {
      problemas.push(`se esperaba éxito y llegó ${JSON.stringify(salida)}`);
    }
    if (typeof salida.limitaciones !== "string" || salida.limitaciones === "") {
      problemas.push("la respuesta no trae limitaciones");
    }
    for (const [ruta, esperado] of Object.entries(caso.esperado ?? {})) {
      const recibido = porRuta(salida, ruta);
      if (JSON.stringify(recibido) !== JSON.stringify(esperado)) {
        problemas.push(`${ruta}: se esperaba ${JSON.stringify(esperado)} y llegó ${JSON.stringify(recibido)}`);
      }
    }
  }
  if (problemas.length > 0) {
    fallos += 1;
    console.error(`FALLA ${caso.nombre}`);
    for (const problema of problemas) {
      console.error(`  ${problema}`);
    }
  } else {
    console.log(`ok    ${caso.nombre}`);
  }
}

if (fallos > 0) {
  console.error(`${fallos} caso(s) fallaron`);
  process.exit(1);
}
console.log(`${bateria.casos.length} casos coinciden con el resultado esperado`);
