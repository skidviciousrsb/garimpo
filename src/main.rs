mod catalogo;
mod config;
mod db;
mod garimpo;
mod juiz;
mod mistura;
mod pessoas;
mod textos;
mod web;
mod youtube;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "garimpo", about = "Encontra vídeos do YouTube que valem a pena. / Finds YouTube videos worth your time.")]
struct Cli {
    /// Arquivo de configuração.
    #[arg(short, long, default_value = "garimpo.toml")]
    config: PathBuf,
    /// Só este perfil (número). Sem isto, coletar, julgar e rodar passam por todos.
    #[arg(short, long, global = true)]
    perfil: Option<String>,
    #[command(subcommand)]
    acao: Acao,
}

#[derive(Subcommand)]
enum Acao {
    /// Busca vídeos novos (não gasta IA).
    Coletar,
    /// Dá nota aos vídeos coletados.
    Julgar {
        /// Quantos vídeos julgar nesta vez, em cada perfil.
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
    /// Mostra os perfis.
    #[command(alias = "profiles")]
    Perfis,
    /// Define a senha de um perfil (lida do teclado). Também serve para recuperar o acesso.
    #[command(alias = "password")]
    Senha {
        /// Nome do perfil.
        nome: String,
    },
}

/// Um perfil aberto: número, configuração e banco.
struct Perfil {
    id: String,
    cfg: config::Config,
    banco: db::Banco,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg_arquivo = config::Config::ler(&cli.config)?;
    let principal = db::Banco::abrir(std::path::Path::new(&cfg_arquivo.geral.banco))?;
    let yt = youtube::YouTube::novo(&cfg_arquivo.geral.yt_dlp);

    let todas = pessoas::lista(&principal)?;
    let escolhidas: Vec<String> = match &cli.perfil {
        Some(id) if todas.iter().any(|p| &p.id == id) => vec![id.clone()],
        Some(id) => bail!("não existe o perfil {id} (veja: garimpo perfis)"),
        None => todas.iter().map(|p| p.id.clone()).collect(),
    };
    let abrir = |id: &str| -> Result<Perfil> {
        let banco = db::Banco::abrir(&pessoas::caminho_banco(&cfg_arquivo, id))?;
        let cfg = pessoas::cfg_do_perfil(&cfg_arquivo, &banco, id)?;
        Ok(Perfil { id: id.to_string(), cfg, banco })
    };

    match cli.acao {
        Acao::Coletar => {
            for id in &escolhidas {
                let p = abrir(id)?;
                let n = garimpo::coletar(&p.cfg, &p.banco, &yt).await?;
                println!("perfil {id}: {n} vídeos novos achados");
            }
        }
        Acao::Julgar { limite } => {
            let perfis: Vec<Perfil> = escolhidas.iter().map(|id| abrir(id)).collect::<Result<_>>()?;
            julgar_revezando(&perfis, &principal, &yt, limite.unwrap_or(cfg_arquivo.geral.julgar_por_rodada)).await?;
        }
        Acao::Rodar => {
            // Cada perfil tem a sua trava: a rodada pula o que outra já está fazendo.
            let mut perfis = Vec::new();
            let mut travas = Vec::new();
            for id in &escolhidas {
                match pessoas::Trava::pegar(&cfg_arquivo, id) {
                    Some(t) => {
                        travas.push(t);
                        perfis.push(abrir(id)?);
                    }
                    None => println!("perfil {id}: já tem uma rodada em andamento"),
                }
            }
            for p in &perfis {
                let n = garimpo::coletar(&p.cfg, &p.banco, &yt).await?;
                println!("perfil {}: {n} vídeos novos achados", p.id);
            }
            julgar_revezando(&perfis, &principal, &yt, cfg_arquivo.geral.julgar_por_rodada).await?;
            for p in &perfis {
                garimpo::atualizar_canais(&p.cfg, &p.banco, &yt).await?;
            }
            drop(travas);
        }
        Acao::Lista { tema, tudo } => {
            let id = cli.perfil.as_deref().unwrap_or(pessoas::PRINCIPAL);
            let p = abrir(id)?;
            let minima = if tudo { 0 } else { p.cfg.ia.nota_minima };
            for c in p.banco.cartoes(minima, tema.as_deref(), true, None)? {
                println!(
                    "{:>2} | {} | {} ({} min) | {}\n     {}\n     por quê: {}\n     https://youtu.be/{}\n",
                    c.nota, c.tema, c.titulo, c.duracao / 60, c.canal, c.resumo, c.porque, c.id
                );
            }
            let (total, descartados, julgados, esperando) = p.banco.resumo()?;
            println!(
                "{total} achados, {descartados} descartados sem IA, {julgados} julgados, {esperando} esperando. Gasto do mês (todos os perfis): US$ {:.4}",
                principal.gasto_do_mes()?
            );
        }
        Acao::Servir => {
            let caminho = std::fs::canonicalize(&cli.config).unwrap_or(cli.config.clone());
            web::servir(cfg_arquivo, principal, caminho).await?
        }
        Acao::AtualizarCanais => {
            for id in &escolhidas {
                let p = abrir(id)?;
                let n = garimpo::atualizar_canais(&p.cfg, &p.banco, &yt).await?;
                println!("perfil {id}: {n} canais atualizados");
            }
        }
        Acao::Perfis => {
            for p in &todas {
                let nome = if p.nome.is_empty() { "(sem nome)" } else { &p.nome };
                let senha = if p.senha.is_some() { "com senha" } else { "sem senha" };
                println!("{}  {nome}  ({senha})  {}", p.id, pessoas::caminho_banco(&cfg_arquivo, &p.id).display());
            }
        }
        Acao::Senha { nome } => {
            let alvo = todas
                .iter()
                .find(|p| p.nome.to_lowercase() == nome.trim().to_lowercase())
                .or_else(|| todas.iter().find(|p| p.id == nome.trim()));
            let Some(alvo) = alvo else {
                bail!("não existe perfil com o nome {nome} (veja: garimpo perfis)");
            };
            if alvo.nome.is_empty() {
                bail!("dê um nome a este perfil na tela (Ajustes) antes de pôr senha: o nome é o usuário do login");
            }
            eprintln!("Senha nova para {} (pelo menos {} caracteres), depois Enter:", alvo.nome, pessoas::SENHA_MINIMA);
            let mut linha = String::new();
            std::io::stdin().read_line(&mut linha)?;
            let senha = linha.trim_end_matches(['\n', '\r']);
            if senha.chars().count() < pessoas::SENHA_MINIMA {
                bail!("senha curta demais");
            }
            pessoas::definir_senha(&principal, &alvo.id, senha)?;
            println!("senha de {} guardada", alvo.nome);
        }
    }
    Ok(())
}

/// Julga revezando os perfis, de 10 em 10, para ninguém ficar sem vez quando o teto do mês
/// (que é um só para todos) estiver perto.
async fn julgar_revezando(perfis: &[Perfil], principal: &db::Banco, yt: &youtube::YouTube, limite: usize) -> Result<()> {
    let mut juizes = Vec::new();
    for p in perfis {
        juizes.push(if p.cfg.temas.is_empty() { None } else { Some(juiz::Juiz::novo(&p.cfg)?) });
    }
    let mut feitos = vec![0usize; perfis.len()];
    let mut terminou = vec![false; perfis.len()];
    let (mut julgados, mut aprovados, mut custo) = (0, 0, 0.0);
    let mut teto = false;
    while !teto && terminou.iter().any(|t| !t) {
        for (i, p) in perfis.iter().enumerate() {
            if terminou[i] {
                continue;
            }
            let Some(juiz) = &juizes[i] else {
                terminou[i] = true;
                continue;
            };
            let vez = 10.min(limite - feitos[i]);
            let r = garimpo::julgar(&p.cfg, &p.banco, principal, yt, juiz, vez).await?;
            feitos[i] += r.julgados;
            julgados += r.julgados;
            aprovados += r.aprovados;
            custo += r.custo;
            // Fila vazia, erro seguido ou cota da rodada cheia: este perfil acabou.
            if r.vistos < vez || feitos[i] >= limite {
                terminou[i] = true;
            }
            if r.parou_no_teto {
                teto = true;
                break;
            }
        }
    }
    println!(
        "{julgados} julgados, {aprovados} aprovados, custo US$ {custo:.4}{}",
        if teto { " (parou: chegou no teto do mês)" } else { "" }
    );
    Ok(())
}

/// Começa em segundo plano a rodada de um perfil (depois que a pessoa escolhe assuntos novos).
pub fn comecar_rodada(caminho_config: &std::path::Path, perfil: &str) {
    let Ok(programa) = std::env::current_exe() else { return };
    let filho = tokio::process::Command::new(programa)
        .arg("-c")
        .arg(caminho_config)
        .arg("--perfil")
        .arg(perfil)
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
