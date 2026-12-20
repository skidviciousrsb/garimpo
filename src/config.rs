//! Leitura do arquivo de configuração (garimpo.toml).

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub geral: Geral,
    pub ia: Ia,
    #[serde(default)]
    pub filtro: Filtro,
    #[serde(default)]
    pub web: Web,
    #[serde(rename = "tema", default)]
    pub temas: Vec<Tema>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Geral {
    /// Arquivo do banco SQLite.
    pub banco: String,
    /// Caminho do executável yt-dlp.
    pub yt_dlp: String,
    /// Quantos resultados ler de cada busca.
    pub resultados_por_busca: usize,
    /// Quantos vídeos recentes ler de cada canal acompanhado.
    pub videos_por_canal: usize,
    /// Período das buscas: "semana" ou "mes".
    pub periodo: String,
    /// Quantos vídeos a IA julga, no máximo, por rodada.
    pub julgar_por_rodada: usize,
    /// Língua da tela e dos resumos da IA: "pt" ou "en".
    #[serde(alias = "idioma", alias = "language")]
    pub lingua: String,
}

impl Default for Geral {
    fn default() -> Self {
        Self {
            banco: "garimpo.db".into(),
            yt_dlp: "yt-dlp".into(),
            resultados_por_busca: 12,
            videos_por_canal: 4,
            periodo: "mes".into(),
            julgar_por_rodada: 60,
            lingua: "pt".into(),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct Ia {
    /// Qual IA usar: "anthropic", "openai", "deepseek", "gemini", "qwen", "kimi", "glm",
    /// "mistral", "groq", "openrouter", "grok", "together", "perplexity", "ollama",
    /// "lmstudio" ou "compativel" (qualquer outra que fale o protocolo de chat da OpenAI).
    pub provedor: String,
    pub modelo: String,
    /// Endereço da IA. Só é obrigatório para "compativel"; nos outros, troca o padrão.
    #[serde(default)]
    pub url: Option<String>,
    /// Nome da variável de ambiente com a chave, se não quiser o nome padrão do provedor.
    #[serde(default)]
    pub chave_env: Option<String>,
    /// Teto de gasto por mês, em dólares. Ao chegar nele, o Garimpo para de julgar até o mês virar.
    #[serde(default = "teto_padrao")]
    pub teto_mensal_usd: f64,
    /// Preço por milhão de tokens de entrada e de saída (para controlar o teto).
    #[serde(default)]
    pub preco_entrada: f64,
    #[serde(default)]
    pub preco_saida: f64,
    /// Nota mínima (0 a 10) para o vídeo aparecer na lista.
    #[serde(default = "nota_padrao")]
    pub nota_minima: u8,
    /// Quanto da legenda vai para a IA (em palavras).
    #[serde(default = "palavras_padrao")]
    pub palavras_da_legenda: usize,
    /// Gosto pessoal, em texto livre. Entra nas instruções da IA.
    #[serde(default)]
    pub gosto: String,
}

fn teto_padrao() -> f64 {
    5.0
}
fn nota_padrao() -> u8 {
    7
}
fn palavras_padrao() -> usize {
    2500
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Filtro {
    /// Vídeos mais curtos que isto (em segundos) são descartados antes da IA.
    pub duracao_minima: u64,
    /// Vídeos mais longos que isto (em segundos) são descartados antes da IA.
    pub duracao_maxima: u64,
    /// Trechos que descartam o vídeo se aparecerem no título (sem diferenciar maiúsculas).
    pub titulo_proibido: Vec<String>,
    /// Idiomas aceitos, em duas letras ("pt", "en"). Vazio aceita todos.
    pub idiomas: Vec<String>,
    /// Canal com mediana de visualizações abaixo disto leva no máximo nota 6
    /// (fábricas de vídeo feitas por IA quase ninguém assiste). 0 desliga.
    pub mediana_minima_canal: u64,
}

impl Default for Filtro {
    fn default() -> Self {
        Self {
            duracao_minima: 300,
            duracao_maxima: 3 * 3600,
            titulo_proibido: vec![],
            idiomas: vec![],
            mediana_minima_canal: 100,
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct Web {
    pub endereco: String,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            endereco: "127.0.0.1:8470".into(),
        }
    }
}

#[derive(Debug, Deserialize, serde::Serialize, Clone, PartialEq)]
pub struct Tema {
    pub nome: String,
    /// Buscas por idioma, por exemplo { pt = ["..."], en = ["..."] }.
    pub buscas: BTreeMap<String, Vec<String>>,
}

impl Config {
    pub fn ler(caminho: &Path) -> Result<Self> {
        let texto = std::fs::read_to_string(caminho)
            .with_context(|| format!("não consegui ler {}", caminho.display()))?;
        let cfg: Config = toml::from_str(&texto)
            .with_context(|| format!("erro no arquivo {}", caminho.display()))?;
        // Os temas podem vir daqui ([[tema]]) ou da primeira tela, guardados no banco.
        Ok(cfg)
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn exemplos_abrem() {
        for arquivo in ["garimpo.exemplo.toml", "garimpo.example.toml"] {
            let cfg = super::Config::ler(std::path::Path::new(arquivo)).unwrap();
            assert_eq!(cfg.ia.provedor, "anthropic");
            assert!(cfg.temas.is_empty());
        }
    }
}
