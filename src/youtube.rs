//! Conversa com o YouTube pelo yt-dlp (busca, canais, detalhes e legenda).
//! Não usa chave de API: o yt-dlp lê as páginas públicas.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct Achado {
    pub id: String,
    pub titulo: String,
    pub canal: String,
    pub canal_id: String,
    pub duracao: u64,
    pub views: u64,
    pub ao_vivo: bool,
}

#[derive(Debug, Clone)]
pub struct Detalhes {
    pub titulo: String,
    pub descricao: String,
    pub idioma: Option<String>,
    pub publicado: Option<String>,
    pub legenda: Option<String>,
}

impl Detalhes {
    /// Idioma de duas letras ("pt", "en"...), se der para saber.
    pub fn idioma_curto(&self) -> Option<String> {
        self.idioma
            .as_deref()
            .map(|l| l.split(['-', '_']).next().unwrap_or(l).to_lowercase())
            .filter(|l| !l.is_empty())
    }
}

pub struct YouTube {
    yt_dlp: String,
    http: reqwest::Client,
}

impl YouTube {
    pub fn novo(yt_dlp: &str) -> Self {
        Self {
            yt_dlp: yt_dlp.to_string(),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("cliente http"),
        }
    }

    async fn rodar(&self, args: &[&str]) -> Result<Value> {
        let saida = tokio::time::timeout(
            Duration::from_secs(120),
            Command::new(&self.yt_dlp)
                .args(["--no-warnings", "--ignore-no-formats-error", "-J"])
                .args(args)
                .kill_on_drop(true)
                .output(),
        )
        .await
        .context("yt-dlp demorou demais")?
        .with_context(|| format!("não consegui rodar {}", self.yt_dlp))?;
        if !saida.status.success() {
            let erro = String::from_utf8_lossy(&saida.stderr);
            bail!("yt-dlp falhou: {}", erro.lines().last().unwrap_or("").trim());
        }
        Ok(serde_json::from_slice(&saida.stdout)?)
    }

    /// Busca vídeos recentes. `periodo`: "semana" ou "mes". `idioma`: "pt", "en"...
    /// `jeito` muda a busca de uma rodada para outra, para não achar sempre os mesmos:
    /// 0 = mais relevantes; 1 = mais novos; 2 = a página seguinte dos mais relevantes.
    pub async fn buscar(&self, texto: &str, idioma: &str, periodo: &str, limite: usize, jeito: u8) -> Result<Vec<Achado>> {
        // Filtros da própria busca do YouTube: tipo "vídeo" + data de envio (+ ordem).
        let semana = periodo == "semana";
        let sp = match (jeito, semana) {
            (1, true) => "CAISBAgDEAE%3D",
            (1, false) => "CAISBAgEEAE%3D",
            (_, true) => "EgQIAxAB",
            (_, false) => "EgQIBBAB",
        };
        let url = format!(
            "https://www.youtube.com/results?search_query={}&sp={}",
            urlencoding::encode(texto),
            sp
        );
        let lang = format!("youtube:lang={idioma}");
        let (inicio, fim) = if jeito == 2 { (limite + 1, 2 * limite) } else { (1, limite) };
        let (inicio, fim) = (inicio.to_string(), fim.to_string());
        let d = self
            .rodar(&[
                "--flat-playlist",
                "--playlist-start",
                &inicio,
                "--playlist-end",
                &fim,
                "--extractor-args",
                &lang,
                &url,
            ])
            .await?;
        Ok(entradas(&d, None))
    }

    /// Vídeos mais recentes de um canal.
    pub async fn do_canal(&self, canal_id: &str, limite: usize) -> Result<Vec<Achado>> {
        let url = format!("https://www.youtube.com/channel/{canal_id}/videos");
        let fim = limite.to_string();
        let d = self.rodar(&["--flat-playlist", "--playlist-end", &fim, &url]).await?;
        let nome = d["channel"].as_str().or(d["uploader"].as_str()).unwrap_or("").to_string();
        Ok(entradas(&d, Some((canal_id, &nome))))
    }

    /// Tamanho de um canal: quantos vídeos recentes e a mediana de visualizações deles.
    pub async fn perfil_canal(&self, canal_id: &str) -> Result<(u64, u64, Option<String>)> {
        let url = format!("https://www.youtube.com/channel/{canal_id}/videos");
        let d = self.rodar(&["--flat-playlist", "--playlist-end", "30", &url]).await?;
        let mut views: Vec<u64> = d["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| e["view_count"].as_u64().unwrap_or(0))
            .collect();
        views.sort_unstable();
        let mediana = views.get(views.len() / 2).copied().unwrap_or(0);
        Ok((views.len() as u64, mediana, avatar(&d)))
    }

    /// Descrição, idioma e legenda de um vídeo.
    pub async fn detalhes(&self, id: &str) -> Result<Detalhes> {
        let url = format!("https://www.youtube.com/watch?v={id}");
        let d = self.rodar(&["--skip-download", &url]).await?;
        let mut idioma = d["language"].as_str().map(str::to_string);
        let legenda = match escolher_legenda(&d, idioma.as_deref()) {
            Some((faixa, u)) => {
                // Sem idioma declarado, vale o da legenda original.
                if idioma.is_none() {
                    idioma = Some(faixa.trim_end_matches("-orig").to_string());
                }
                self.baixar_legenda(&u).await.ok().filter(|t| t.len() > 200)
            }
            None => None,
        };
        Ok(Detalhes {
            titulo: d["title"].as_str().unwrap_or("").to_string(),
            descricao: d["description"].as_str().unwrap_or("").to_string(),
            idioma,
            publicado: d["upload_date"].as_str().map(str::to_string),
            legenda,
        })
    }

    async fn baixar_legenda(&self, url: &str) -> Result<String> {
        let j: Value = self.http.get(url).send().await?.error_for_status()?.json().await?;
        let mut texto = String::new();
        for ev in j["events"].as_array().into_iter().flatten() {
            for seg in ev["segs"].as_array().into_iter().flatten() {
                if let Some(t) = seg["utf8"].as_str() {
                    texto.push_str(t);
                }
            }
            texto.push(' ');
        }
        Ok(texto.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// Foto do canal: a miniatura quadrada, num tamanho pequeno.
fn avatar(d: &Value) -> Option<String> {
    let lista = d["thumbnails"].as_array()?;
    let quadrada = lista
        .iter()
        .find(|t| t["width"].as_u64().is_some() && t["width"] == t["height"])
        .or_else(|| lista.iter().find(|t| t["id"] == "avatar_uncropped"))?;
    let url = quadrada["url"].as_str()?;
    // As fotos do YouTube aceitam o tamanho no fim do endereço (=s900-...).
    Some(match url.find("=s") {
        Some(i) => format!("{}=s88-c-k-c0x00ffffff-no-rj", &url[..i]),
        None => url.to_string(),
    })
}

fn entradas(d: &Value, canal: Option<(&str, &str)>) -> Vec<Achado> {
    let mut v = Vec::new();
    for e in d["entries"].as_array().into_iter().flatten() {
        let Some(id) = e["id"].as_str() else { continue };
        // Ignora canais e listas que aparecem no meio da busca.
        if id.len() != 11 {
            continue;
        }
        let (canal_id, nome) = match canal {
            Some((c, n)) => (c.to_string(), n.to_string()),
            None => (
                e["channel_id"].as_str().unwrap_or("").to_string(),
                e["channel"].as_str().or(e["uploader"].as_str()).unwrap_or("").to_string(),
            ),
        };
        if canal_id.is_empty() {
            continue;
        }
        let url = e["url"].as_str().unwrap_or("");
        v.push(Achado {
            id: id.to_string(),
            titulo: e["title"].as_str().unwrap_or("").to_string(),
            canal: nome,
            canal_id,
            duracao: e["duration"].as_f64().unwrap_or(0.0) as u64,
            views: e["view_count"].as_u64().unwrap_or(0),
            ao_vivo: url.contains("/shorts/")
                || matches!(e["live_status"].as_str(), Some("is_live" | "is_upcoming")),
        });
    }
    v
}

/// Escolhe a legenda no idioma original: primeiro a feita por gente, depois a automática.
fn escolher_legenda(d: &Value, idioma: Option<&str>) -> Option<(String, String)> {
    let base = idioma.map(|l| l.split('-').next().unwrap_or(l).to_lowercase());
    let json3 = |lista: &Value| -> Option<String> {
        lista.as_array()?.iter().find(|f| f["ext"] == "json3")?["url"]
            .as_str()
            .map(str::to_string)
    };
    let manuais = d["subtitles"].as_object();
    let auto = d["automatic_captions"].as_object();

    if let (Some(m), Some(b)) = (manuais, base.as_ref()) {
        if let Some((k, l)) = m.iter().find(|(k, _)| k.to_lowercase().starts_with(b.as_str())) {
            if let Some(u) = json3(l) {
                return Some((k.clone(), u));
            }
        }
    }
    if let Some(a) = auto {
        // A trilha original vem marcada com "-orig"; o resto são traduções automáticas.
        if let Some((k, l)) = a.iter().find(|(k, _)| k.ends_with("-orig")) {
            if let Some(u) = json3(l) {
                return Some((k.clone(), u));
            }
        }
        if let Some(b) = base.as_ref() {
            if let Some(l) = a.get(b.as_str()) {
                return json3(l).map(|u| (b.clone(), u));
            }
        }
    }
    if let Some(m) = manuais {
        if let Some((k, l)) = m.iter().find(|(k, _)| k.starts_with("en") || k.starts_with("pt")) {
            return json3(l).map(|u| (k.clone(), u));
        }
    }
    None
}

/// Corta a legenda para caber no limite, guardando começo, meio e fim.
pub fn encurtar(texto: &str, limite: usize) -> String {
    let p: Vec<&str> = texto.split_whitespace().collect();
    if p.len() <= limite {
        return p.join(" ");
    }
    let ini = limite * 60 / 100;
    let meio = limite * 25 / 100;
    let fim = limite - ini - meio;
    let m0 = p.len() / 2 - meio / 2;
    format!(
        "{} [...] {} [...] {}",
        p[..ini].join(" "),
        p[m0..m0 + meio].join(" "),
        p[p.len() - fim..].join(" ")
    )
}
