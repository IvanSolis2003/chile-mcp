mod acceso;
mod aplicacion;

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, bail};
use chile_core::consultas::Consultas;
use chile_core::indicadores::{ErrorIndicador, convertir_monto, obtener_indicador};
use chile_mcp::servir_stdio;
use chile_providers::{BancoCentral, ConCache, ConfiguracionBde, Respaldo};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::aplicacion::{ConfiguracionHttp, armar};

const LARGO_MINIMO_TOKEN: usize = 16;
const LIMITE_POR_MINUTO: u32 = 300;

const USO: &str = "uso:
  chile-server indicador <uf|utm|dolar|euro|ipc> [AAAA-MM-DD]
  chile-server convertir <monto> <de> <a> [AAAA-MM-DD]
  chile-server http
  chile-server stdio";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match ejecutar(&argumentos).await {
        Ok(salida) => {
            if let Some(salida) = salida {
                println!("{salida}");
            }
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

fn iniciar_registro() {
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .init();
}

fn variable(nombre: &str) -> Option<String> {
    std::env::var(nombre).ok().filter(|valor| !valor.is_empty())
}

fn configuracion_http() -> anyhow::Result<ConfiguracionHttp> {
    let token = variable("CHILE_MCP_TOKEN")
        .context("falta la variable CHILE_MCP_TOKEN para proteger el servidor HTTP")?;
    if token.len() < LARGO_MINIMO_TOKEN {
        bail!("CHILE_MCP_TOKEN debe tener al menos {LARGO_MINIMO_TOKEN} caracteres");
    }
    let direccion = variable("CHILE_MCP_DIRECCION").unwrap_or_else(|| "127.0.0.1:8080".to_string());
    let hosts =
        variable("CHILE_MCP_HOSTS").unwrap_or_else(|| "localhost,127.0.0.1,::1".to_string());

    Ok(ConfiguracionHttp {
        direccion: direccion
            .parse::<SocketAddr>()
            .with_context(|| format!("la dirección '{direccion}' no es válida"))?,
        hosts_permitidos: hosts
            .split(',')
            .map(str::trim)
            .filter(|host| !host.is_empty())
            .map(String::from)
            .collect(),
        token,
        limite_por_minuto: limite_por_minuto()?,
    })
}

fn limite_por_minuto() -> anyhow::Result<u32> {
    let Some(texto) = variable("CHILE_MCP_LIMITE_POR_MINUTO") else {
        return Ok(LIMITE_POR_MINUTO);
    };

    texto
        .parse()
        .ok()
        .filter(|limite| *limite > 0)
        .with_context(|| format!("CHILE_MCP_LIMITE_POR_MINUTO no es un número válido: '{texto}'"))
}

async fn esperar_senal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminar) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminar.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

async fn servir_por_http() -> anyhow::Result<()> {
    iniciar_registro();
    let configuracion = configuracion_http()?;
    let cancelacion = CancellationToken::new();
    let consultas = Arc::new(Consultas::nuevas(fuente()?));
    let router = armar(consultas, &configuracion, cancelacion.clone());
    let escucha = TcpListener::bind(configuracion.direccion)
        .await
        .with_context(|| format!("no se pudo abrir {}", configuracion.direccion))?;
    tracing::info!(direccion = %configuracion.direccion, "servidor escuchando: MCP en /mcp y REST en /v1");

    let senal = cancelacion.clone();
    tokio::spawn(async move {
        esperar_senal().await;
        senal.cancel();
    });

    axum::serve(escucha, router)
        .with_graceful_shutdown(cancelacion.cancelled_owned())
        .await?;
    Ok(())
}

async fn ejecutar(argumentos: &[String]) -> anyhow::Result<Option<String>> {
    let salida = match argumentos {
        [orden] if orden == "http" => {
            servir_por_http().await?;
            return Ok(None);
        }
        [orden] if orden == "stdio" => {
            iniciar_registro();
            servir_stdio(Arc::new(Consultas::nuevas(fuente()?))).await?;
            return Ok(None);
        }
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

    Ok(Some(salida))
}
