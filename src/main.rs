mod config;
mod db;
mod garimpo;
mod juiz;
mod web;
mod youtube;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "garimpo", about = "Encontra vídeos do YouTube que valem a pena.")]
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
    Servir,
    /// Busca a foto dos canais aprovados que ainda não têm foto.
    AtualizarCanais,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = config::Config::ler(&cli.config)?;
    let banco = db::Banco::abrir(std::path::Path::new(&cfg.geral.banco))?;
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
        Acao::Servir => web::servir(cfg, banco).await?,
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
