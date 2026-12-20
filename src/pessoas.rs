//! Perfis: cada pessoa da casa tem os próprios assuntos, gostos, opiniões e canais
//! bloqueados, num banco só dela. O primeiro perfil usa o banco do arquivo de
//! configuração; o gasto com a IA fica sempre nele, para valer um teto só para todos.

use crate::config::Config;
use crate::db::Banco;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const PRINCIPAL: &str = "1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pessoa {
    pub id: String,
    pub nome: String,
    /// Senha embaralhada (argon2). Nunca a senha em si.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub senha: Option<String>,
}

/// Com qualquer senha cadastrada, a tela pede login a todos.
pub fn protegido(pessoas: &[Pessoa]) -> bool {
    pessoas.iter().any(|p| p.senha.is_some())
}

/// Perfis guardados no banco principal. Sem nenhum, existe só o principal, sem nome.
pub fn lista(principal: &Banco) -> Result<Vec<Pessoa>> {
    let guardadas: Vec<Pessoa> = principal
        .ajuste("pessoas")?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    if guardadas.iter().any(|p| p.id == PRINCIPAL) {
        Ok(guardadas)
    } else {
        let mut todas = vec![Pessoa { id: PRINCIPAL.into(), nome: String::new(), senha: None }];
        todas.extend(guardadas);
        Ok(todas)
    }
}

pub fn guardar(principal: &Banco, pessoas: &[Pessoa]) -> Result<()> {
    principal.definir_ajuste("pessoas", &serde_json::to_string(pessoas)?)
}

/// Cria um perfil novo e devolve o número dele.
pub fn criar(principal: &Banco, nome: &str, senha: Option<&str>) -> Result<String> {
    let mut todas = lista(principal)?;
    let proximo = todas.iter().filter_map(|p| p.id.parse::<u32>().ok()).max().unwrap_or(1) + 1;
    let id = proximo.to_string();
    let senha = senha.map(embaralhar).transpose()?;
    todas.push(Pessoa { id: id.clone(), nome: limpar_nome(nome), senha });
    guardar(principal, &todas)?;
    Ok(id)
}

/// Outro perfil já usa este nome (o nome é o "usuário" do login)?
pub fn nome_em_uso(pessoas: &[Pessoa], nome: &str, exceto: &str) -> bool {
    let n = limpar_nome(nome).to_lowercase();
    pessoas.iter().any(|p| p.id != exceto && p.nome.to_lowercase() == n)
}

pub const SENHA_MINIMA: usize = 8;

pub fn definir_senha(principal: &Banco, id: &str, senha: &str) -> Result<()> {
    let mut todas = lista(principal)?;
    let hash = embaralhar(senha)?;
    if let Some(p) = todas.iter_mut().find(|p| p.id == id) {
        p.senha = Some(hash);
    }
    guardar(principal, &todas)?;
    // Senha nova: quem estava conectado com a antiga precisa entrar de novo.
    principal.apagar_sessoes_de(id)
}

/// Confere nome e senha. Devolve o perfil, se baterem.
pub fn conferir(pessoas: &[Pessoa], nome: &str, senha: &str) -> Option<String> {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    let n = limpar_nome(nome).to_lowercase();
    let p = pessoas.iter().find(|p| p.nome.to_lowercase() == n)?;
    let hash = PasswordHash::new(p.senha.as_deref()?).ok()?;
    Argon2::default().verify_password(senha.as_bytes(), &hash).ok()?;
    Some(p.id.clone())
}

pub fn senha_confere(p: &Pessoa, senha: &str) -> bool {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    let Some(h) = p.senha.as_deref().and_then(|h| PasswordHash::new(h).ok()) else { return false };
    Argon2::default().verify_password(senha.as_bytes(), &h).is_ok()
}

fn embaralhar(senha: &str) -> Result<String> {
    use argon2::password_hash::{PasswordHasher, SaltString, rand_core::OsRng};
    let sal = SaltString::generate(&mut OsRng);
    argon2::Argon2::default()
        .hash_password(senha.as_bytes(), &sal)
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("não consegui guardar a senha: {e}"))
}

/// Ficha de entrada sorteada (fica guardada no navegador para não pedir a senha de novo).
pub fn nova_ficha() -> String {
    use argon2::password_hash::rand_core::{OsRng, RngCore};
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn renomear(principal: &Banco, id: &str, nome: &str) -> Result<()> {
    let mut todas = lista(principal)?;
    if let Some(p) = todas.iter_mut().find(|p| p.id == id) {
        p.nome = limpar_nome(nome);
    }
    guardar(principal, &todas)
}

fn limpar_nome(nome: &str) -> String {
    nome.trim().chars().filter(|c| !c.is_control()).take(30).collect()
}

/// Arquivo do banco de cada perfil: o principal é o do arquivo de configuração,
/// os outros ficam ao lado ("garimpo.db" vira "garimpo-2.db").
pub fn caminho_banco(cfg: &Config, id: &str) -> PathBuf {
    let base = Path::new(&cfg.geral.banco);
    if id == PRINCIPAL {
        return base.to_path_buf();
    }
    let nome = base.file_stem().and_then(|s| s.to_str()).unwrap_or("garimpo");
    base.with_file_name(format!("{nome}-{id}.db"))
}

/// Configuração de um perfil: o arquivo serve de base, e as escolhas da pessoa valem mais.
/// Assuntos e gosto do arquivo são só do perfil principal: um perfil novo começa do zero,
/// pela primeira tela.
pub fn cfg_do_perfil(base: &Config, banco: &Banco, id: &str) -> Result<Config> {
    let mut c = base.clone();
    if id != PRINCIPAL {
        c.temas.clear();
        c.ia.gosto.clear();
    }
    banco.aplicar_ajustes(&mut c)?;
    Ok(c)
}

// ---------- uma rodada por vez em cada perfil

fn arquivo_trava(cfg: &Config, id: &str) -> PathBuf {
    PathBuf::from(format!("{}.rodando", caminho_banco(cfg, id).display()))
}

/// Uma rodada deste perfil está acontecendo agora.
pub fn rodada_em_andamento(cfg: &Config, id: &str) -> bool {
    let caminho = arquivo_trava(cfg, id);
    let Ok(meta) = std::fs::metadata(&caminho) else { return false };
    let recente = meta.modified().ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() < 3 * 3600).unwrap_or(true);
    if !recente {
        return false;
    }
    // Rodada que caiu no meio deixa o arquivo para trás: vale só se o programa ainda existe.
    if cfg!(target_os = "linux") {
        if let Some(pid) = std::fs::read_to_string(&caminho).ok().and_then(|s| s.trim().parse::<u32>().ok()) {
            return Path::new(&format!("/proc/{pid}")).exists();
        }
    }
    true
}

/// Marca que a rodada de um perfil começou; o arquivo some quando ela termina, mesmo com erro.
pub struct Trava(PathBuf);

impl Trava {
    pub fn pegar(cfg: &Config, id: &str) -> Option<Self> {
        if rodada_em_andamento(cfg, id) {
            return None;
        }
        let caminho = arquivo_trava(cfg, id);
        std::fs::write(&caminho, std::process::id().to_string()).ok()?;
        Some(Trava(caminho))
    }
}

impl Drop for Trava {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn arquivos_dos_perfis() {
        let cfg: Config = toml::from_str("[geral]\nbanco = \"/x/garimpo.db\"\n[ia]\nprovedor = \"ollama\"\nmodelo = \"m\"\n").unwrap();
        assert_eq!(caminho_banco(&cfg, "1"), PathBuf::from("/x/garimpo.db"));
        assert_eq!(caminho_banco(&cfg, "2"), PathBuf::from("/x/garimpo-2.db"));
    }

    #[test]
    fn senha() {
        let h = embaralhar("cavalo-azul-42").unwrap();
        assert!(!h.contains("cavalo"));
        let pessoas = vec![
            Pessoa { id: "1".into(), nome: "Anderson".into(), senha: Some(h) },
            Pessoa { id: "2".into(), nome: "Karol".into(), senha: None },
        ];
        assert_eq!(conferir(&pessoas, " anderson ", "cavalo-azul-42").as_deref(), Some("1"));
        assert_eq!(conferir(&pessoas, "Anderson", "errada"), None);
        assert_eq!(conferir(&pessoas, "Karol", ""), None);
        assert!(protegido(&pessoas));
        assert!(nome_em_uso(&pessoas, "KAROL", "1"));
        assert!(!nome_em_uso(&pessoas, "Karol", "2"));
        assert_eq!(nova_ficha().len(), 64);
    }
}
