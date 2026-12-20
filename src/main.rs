mod catalogo;
mod config;
mod db;
mod garimpo;
mod juiz;
mod textos;
mod web;
mod youtube;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "garimpo", about = "Encontra vídeos do YouTube que valem a pena. / Finds YouTube videos worth your time.")]
struct Cli {
    /// Arquivo de configuração.
    #[arg(short, long, default_value = "garimpo.toml")]
    config: PathBuf,
    #[command(subcommand)]
    acao: Acao,
}

#[derive(Subcommand)]
enum Acao {
    /// Busca vídeos novos (não gasta IA).
    Coletar,
    /// Dá nota aos vídeos coletados.
    Julgar {
        /// Quantos vídeos julgar nesta vez.
        #[arg(short, long)]
        limite: Option<usize>,
    },
    /// Coletar e julgar, em seguida.
    #[command(alias = "run")]
    Rodar,
    /// Mostra a lista de vídeos aprovados.
    Lista {
        #[arg(short, long)]
        tema: Option<String>,
        /// Mostra todas as notas, inclusive as reprovadas.
        #[arg(long)]
        tudo: bool,
    },
    /// Abre a tela no navegador (endereço em [web]).
    #[command(alias = "serve")]
    Servir,
    /// Busca a foto dos canais aprovados que ainda não têm foto.
    AtualizarCanais,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg_arquivo = config::Config::ler(&cli.config)?;
    let banco = db::Banco::abrir(std::path::Path::new(&cfg_arquivo.geral.banco))?;
    // O que a pessoa escolheu na tela vale mais que o arquivo.
    let mut cfg = cfg_arquivo.clone();
    banco.aplicar_ajustes(&mut cfg)?;
    let yt = youtube::YouTube::novo(&cfg.geral.yt_dlp);

    match cli.acao {
        Acao::Coletar => {
            let n = garimpo::coletar(&cfg, &banco, &yt).await?;
            println!("{n} vídeos novos achados");
        }
        Acao::Julgar { limite } => {
            let juiz = juiz::Juiz::novo(&cfg)?;
            julgar(&cfg, &banco, &yt, &juiz, limite.unwrap_or(cfg.geral.julgar_por_rodada)).await?;
        }
        Acao::Rodar => {
            let Some(_trava) = Trava::pegar(&cfg) else {
                println!("já tem uma rodada em andamento");
                return Ok(());
            };
            let n = garimpo::coletar(&cfg, &banco, &yt).await?;
            println!("{n} vídeos novos achados");
            let juiz = juiz::Juiz::novo(&cfg)?;
            julgar(&cfg, &banco, &yt, &juiz, cfg.geral.julgar_por_rodada).await?;
            garimpo::atualizar_canais(&cfg, &banco, &yt).await?;
        }
        Acao::Lista { tema, tudo } => {
            let minima = if tudo { 0 } else { cfg.ia.nota_minima };
            for c in banco.cartoes(minima, tema.as_deref(), true, None)? {
                println!(
                    "{:>2} | {} | {} ({} min) | {}\n     {}\n     por quê: {}\n     https://youtu.be/{}\n",
                    c.nota, c.tema, c.titulo, c.duracao / 60, c.canal, c.resumo, c.porque, c.id
                );
            }
            let (total, descartados, julgados, esperando) = banco.resumo()?;
            println!(
                "{total} achados, {descartados} descartados sem IA, {julgados} julgados, {esperando} esperando. Gasto do mês: US$ {:.4}",
                banco.gasto_do_mes()?
            );
        }
        Acao::Servir => {
            let caminho = std::fs::canonicalize(&cli.config).unwrap_or(cli.config.clone());
            web::servir(cfg_arquivo, banco, caminho).await?
        }
        Acao::AtualizarCanais => {
            let n = garimpo::atualizar_canais(&cfg, &banco, &yt).await?;
            println!("{n} canais atualizados");
        }
    }
    Ok(())
}

async fn julgar(
    cfg: &config::Config,
    banco: &db::Banco,
    yt: &youtube::YouTube,
    juiz: &juiz::Juiz,
    limite: usize,
) -> Result<()> {
    let p = garimpo::julgar(cfg, banco, yt, juiz, limite).await?;
    println!(
        "{} julgados, {} aprovados, custo US$ {:.4}{}",
        p.julgados,
        p.aprovados,
        p.custo,
        if p.parou_no_teto { " (parou: chegou no teto do mês)" } else { "" }
    );
    Ok(())
}

// ---------- uma rodada por vez

fn arquivo_trava(cfg: &config::Config) -> PathBuf {
    PathBuf::from(format!("{}.rodando", cfg.geral.banco))
}

/// Uma rodada está acontecendo agora (de até 3 horas atrás).
pub fn rodada_em_andamento(cfg: &config::Config) -> bool {
    std::fs::metadata(arquivo_trava(cfg))
        .and_then(|m| m.modified())
        .map(|t| t.elapsed().map(|d| d.as_secs() < 3 * 3600).unwrap_or(true))
        .unwrap_or(false)
}

/// Marca que uma rodada começou; o arquivo some quando ela termina, mesmo com erro.
struct Trava(PathBuf);

impl Trava {
    fn pegar(cfg: &config::Config) -> Option<Self> {
        if rodada_em_andamento(cfg) {
            return None;
        }
        let caminho = arquivo_trava(cfg);
        std::fs::write(&caminho, std::process::id().to_string()).ok()?;
        Some(Trava(caminho))
    }
}

impl Drop for Trava {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Começa uma rodada em segundo plano (depois que a pessoa escolhe assuntos novos).
pub fn comecar_rodada(caminho_config: &std::path::Path) {
    let Ok(programa) = std::env::current_exe() else { return };
    let filho = tokio::process::Command::new(programa)
        .arg("-c")
        .arg(caminho_config)
        .arg("rodar")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .spawn();
    if let Ok(mut filho) = filho {
        tokio::spawn(async move {
            let _ = filho.wait().await;
        });
    }
}
