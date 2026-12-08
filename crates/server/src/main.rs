use std::process::ExitCode;

use anyhow::{Context, bail};
use chile_core::indicadores::{ErrorIndicador, convertir_monto, obtener_indicador};
use chile_providers::{BancoCentral, ConCache, ConfiguracionBde, Respaldo};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;

const USO: &str = "uso:
  chile-server indicador <uf|utm|dolar|euro|ipc> [AAAA-MM-DD]
  chile-server convertir <monto> <de> <a> [AAAA-MM-DD]";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match ejecutar(&argumentos).await {
        Ok(salida) => {
            println!("{salida}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            let codigo = error
                .downcast_ref::<ErrorIndicador>()
                .map_or("ERROR", ErrorIndicador::codigo);
            eprintln!(
                "{}",
                serde_json::json!({"codigo": codigo, "mensaje": format!("{error:#}")})
            );
            ExitCode::FAILURE
        }
    }
}

fn leer_fecha(texto: Option<&String>) -> anyhow::Result<Option<NaiveDate>> {
    texto
        .map(|texto| {
            texto
                .parse()
                .with_context(|| format!("la fecha '{texto}' no tiene el formato AAAA-MM-DD"))
        })
        .transpose()
}

fn fuente() -> anyhow::Result<ConCache<BancoCentral>> {
    let proveedor = BancoCentral::nuevo(ConfiguracionBde {
        token: std::env::var("BDE_TOKEN")
            .ok()
            .filter(|token| !token.is_empty()),
        ..ConfiguracionBde::default()
    })?;
    let ruta = std::env::var("CHILE_MCP_DB").unwrap_or_else(|_| "chile-mcp.sqlite".to_string());

    Ok(ConCache::nuevo(proveedor, Respaldo::abrir(ruta)?))
}

async fn ejecutar(argumentos: &[String]) -> anyhow::Result<String> {
    let salida = match argumentos {
        [orden, codigo, resto @ ..] if orden == "indicador" && resto.len() <= 1 => {
            let valor = obtener_indicador(
                &fuente()?,
                codigo.parse()?,
                leer_fecha(resto.first())?,
                Utc::now(),
            )
            .await?;
            serde_json::to_string_pretty(&valor)?
        }
        [orden, monto, de, a, resto @ ..] if orden == "convertir" && resto.len() <= 1 => {
            let conversion = convertir_monto(
                &fuente()?,
                monto
                    .parse::<Decimal>()
                    .with_context(|| format!("el monto '{monto}' no es un número"))?,
                de.parse()?,
                a.parse()?,
                leer_fecha(resto.first())?,
                Utc::now(),
            )
            .await?;
            serde_json::to_string_pretty(&conversion)?
        }
        _ => bail!(USO),
    };

    Ok(salida)
}
