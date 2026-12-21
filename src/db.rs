//! Banco SQLite: vídeos achados, notas da IA, opiniões e gasto do mês.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub struct Banco {
    pub con: Connection,
}

#[derive(Debug, Clone)]
pub struct VideoNovo {
    pub id: String,
    pub titulo: String,
    pub canal: String,
    pub canal_id: String,
    pub duracao: u64,
    pub views: u64,
    pub tema: String,
    pub idioma: String,
    pub origem: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Exemplo {
    pub titulo: String,
    pub canal: String,
    pub resumo: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Cartao {
    pub id: String,
    pub titulo: String,
    pub canal: String,
    pub canal_id: String,
    pub duracao: u64,
    pub tema: String,
    pub nota: i64,
    pub resumo: String,
    pub porque: String,
    pub idioma: String,
    pub opiniao: Option<i64>,
    pub views: u64,
    pub publicado: Option<String>,
    pub avatar: Option<String>,
    /// Até que segundo a pessoa já assistiu (0 = nunca abriu).
    pub visto: u64,
    pub favorito: bool,
}

const SELECT_CARTAO: &str = "SELECT v.id,v.titulo,v.canal,v.canal_id,v.duracao,n.tema,n.nota,n.resumo,n.porque,v.idioma,o.gostou,v.views,v.publicado,p.avatar,
       COALESCE(a.segundos,0), f.video_id IS NOT NULL
     FROM notas n JOIN videos v ON v.id=n.video_id
     LEFT JOIN opinioes o ON o.video_id=v.id
     LEFT JOIN canais c ON c.canal_id=v.canal_id
     LEFT JOIN perfis p ON p.canal_id=v.canal_id
     LEFT JOIN assistidos a ON a.video_id=v.id
     LEFT JOIN favoritos f ON f.video_id=v.id";

fn ler_cartao(r: &rusqlite::Row) -> rusqlite::Result<Cartao> {
    Ok(Cartao {
        id: r.get(0)?,
        titulo: r.get(1)?,
        canal: r.get(2)?,
        canal_id: r.get(3)?,
        duracao: r.get::<_, i64>(4)? as u64,
        tema: r.get(5)?,
        nota: r.get(6)?,
        resumo: r.get(7)?,
        porque: r.get(8)?,
        idioma: r.get(9)?,
        opiniao: r.get(10)?,
        views: r.get::<_, i64>(11)? as u64,
        publicado: r.get(12)?,
        avatar: r.get(13)?,
        visto: r.get::<_, i64>(14)?.max(0) as u64,
        favorito: r.get(15)?,
    })
}

impl Banco {
    pub fn abrir(caminho: &Path) -> Result<Self> {
        let con = Connection::open(caminho)?;
        con.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA busy_timeout=5000;
             CREATE TABLE IF NOT EXISTS videos (
               id TEXT PRIMARY KEY,
               titulo TEXT NOT NULL,
               canal TEXT NOT NULL,
               canal_id TEXT NOT NULL,
               duracao INTEGER NOT NULL,
               views INTEGER NOT NULL,
               tema TEXT NOT NULL,
               idioma TEXT NOT NULL,
               origem TEXT NOT NULL,
               estado TEXT NOT NULL DEFAULT 'novo',
               motivo TEXT,
               achado_em TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE INDEX IF NOT EXISTS videos_estado ON videos(estado);
             CREATE TABLE IF NOT EXISTS notas (
               video_id TEXT PRIMARY KEY REFERENCES videos(id),
               nota INTEGER NOT NULL,
               tema TEXT NOT NULL,
               resumo TEXT NOT NULL,
               porque TEXT NOT NULL,
               caca_clique INTEGER NOT NULL,
               desgraca INTEGER NOT NULL,
               conselho_vazio INTEGER NOT NULL,
               propaganda INTEGER NOT NULL,
               tinha_legenda INTEGER NOT NULL,
               modelo TEXT NOT NULL,
               custo REAL NOT NULL,
               julgado_em TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE IF NOT EXISTS opinioes (
               video_id TEXT PRIMARY KEY,
               gostou INTEGER NOT NULL,
               em TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE IF NOT EXISTS canais (
               canal_id TEXT PRIMARY KEY,
               nome TEXT NOT NULL,
               bloqueado INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS perfis (
               canal_id TEXT PRIMARY KEY,
               videos INTEGER NOT NULL,
               mediana INTEGER NOT NULL,
               lido_em TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE IF NOT EXISTS gastos (
               mes TEXT PRIMARY KEY,
               usd REAL NOT NULL
             );
             CREATE TABLE IF NOT EXISTS ajustes (
               chave TEXT PRIMARY KEY,
               valor TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sessoes (
               ficha TEXT PRIMARY KEY,
               pessoa TEXT NOT NULL,
               criada TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE IF NOT EXISTS assistidos (
               video_id TEXT PRIMARY KEY,
               segundos INTEGER NOT NULL,
               duracao INTEGER NOT NULL,
               em TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE INDEX IF NOT EXISTS assistidos_em ON assistidos(em);
             CREATE TABLE IF NOT EXISTS favoritos (
               video_id TEXT PRIMARY KEY,
               em TEXT NOT NULL DEFAULT (datetime('now'))
             );
             CREATE TABLE IF NOT EXISTS exibidos (
               video_id TEXT PRIMARY KEY,
               vezes INTEGER NOT NULL,
               visita TEXT NOT NULL,
               em TEXT NOT NULL DEFAULT (datetime('now'))
             );",
        )?;
        let b = Self { con };
        // Colunas que vieram depois da primeira versão.
        b.garantir_coluna("videos", "publicado", "TEXT")?;
        b.garantir_coluna("perfis", "avatar", "TEXT")?;
        Ok(b)
    }

    // ---------- escolhas feitas na tela (valem mais que o arquivo de configuração)

    pub fn ajuste(&self, chave: &str) -> Result<Option<String>> {
        Ok(self
            .con
            .query_row("SELECT valor FROM ajustes WHERE chave=?1", [chave], |r| r.get(0))
            .optional()?)
    }

    pub fn definir_ajuste(&self, chave: &str, valor: &str) -> Result<()> {
        self.con.execute(
            "INSERT INTO ajustes (chave,valor) VALUES (?1,?2) ON CONFLICT(chave) DO UPDATE SET valor=?2",
            params![chave, valor],
        )?;
        Ok(())
    }

    /// Põe na configuração o que a pessoa escolheu na tela.
    pub fn aplicar_ajustes(&self, cfg: &mut crate::config::Config) -> Result<()> {
        if let Some(l) = self.ajuste("lingua")? {
            cfg.geral.lingua = l;
        }
        if let Some(i) = self.ajuste("idiomas")? {
            cfg.filtro.idiomas = i.split(',').filter(|x| !x.is_empty()).map(String::from).collect();
        }
        if let Some(g) = self.ajuste("gosto")? {
            cfg.ia.gosto = g;
        }
        if let Some(t) = self.ajuste("temas")? {
            if let Ok(temas) = serde_json::from_str(&t) {
                cfg.temas = temas;
            }
        }
        Ok(())
    }

    // ---------- quem está conectado (só no banco principal)

    pub fn criar_sessao(&self, ficha: &str, pessoa: &str) -> Result<()> {
        self.con.execute("INSERT INTO sessoes (ficha,pessoa) VALUES (?1,?2)", params![ficha, pessoa])?;
        Ok(())
    }

    /// Dono da ficha, se ela existir e tiver menos de 400 dias.
    pub fn sessao(&self, ficha: &str) -> Result<Option<String>> {
        Ok(self
            .con
            .query_row(
                "SELECT pessoa FROM sessoes WHERE ficha=?1 AND criada > datetime('now','-400 days')",
                [ficha],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn apagar_sessao(&self, ficha: &str) -> Result<()> {
        self.con.execute("DELETE FROM sessoes WHERE ficha=?1", [ficha])?;
        Ok(())
    }

    pub fn apagar_sessoes_de(&self, pessoa: &str) -> Result<()> {
        self.con.execute("DELETE FROM sessoes WHERE pessoa=?1", [pessoa])?;
        Ok(())
    }

    /// Troca o nome de um tema nos vídeos já guardados (por exemplo, ao mudar a língua da tela).
    pub fn renomear_tema(&self, de: &str, para: &str) -> Result<()> {
        self.con.execute("UPDATE notas SET tema=?2 WHERE tema=?1", params![de, para])?;
        self.con.execute("UPDATE videos SET tema=?2 WHERE tema=?1", params![de, para])?;
        Ok(())
    }

    fn garantir_coluna(&self, tabela: &str, coluna: &str, tipo: &str) -> Result<()> {
        let existe: bool = self
            .con
            .prepare(&format!("SELECT 1 FROM pragma_table_info('{tabela}') WHERE name=?1"))?
            .exists([coluna])?;
        if !existe {
            self.con
                .execute_batch(&format!("ALTER TABLE {tabela} ADD COLUMN {coluna} {tipo}"))?;
        }
        Ok(())
    }

    /// Guarda um vídeo achado. Devolve false se ele já existia.
    pub fn guardar_video(&self, v: &VideoNovo) -> Result<bool> {
        let n = self.con.execute(
            "INSERT OR IGNORE INTO videos (id,titulo,canal,canal_id,duracao,views,tema,idioma,origem)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                v.id, v.titulo, v.canal, v.canal_id, v.duracao as i64, v.views as i64, v.tema,
                v.idioma, v.origem
            ],
        )?;
        Ok(n > 0)
    }

    pub fn descartar(&self, id: &str, motivo: &str) -> Result<()> {
        self.con.execute(
            "UPDATE videos SET estado='descartado', motivo=?2 WHERE id=?1",
            params![id, motivo],
        )?;
        Ok(())
    }

    /// Tamanho do canal (vídeos recentes e mediana de visualizações), se lido há menos de 30 dias.
    pub fn perfil(&self, canal_id: &str) -> Result<Option<(u64, u64)>> {
        Ok(self
            .con
            .query_row(
                "SELECT videos, mediana FROM perfis WHERE canal_id=?1 AND lido_em > datetime('now','-30 days')",
                [canal_id],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
            )
            .optional()?)
    }

    pub fn guardar_perfil(&self, canal_id: &str, videos: u64, mediana: u64, avatar: Option<&str>) -> Result<()> {
        self.con.execute(
            "INSERT OR REPLACE INTO perfis (canal_id,videos,mediana,avatar) VALUES (?1,?2,?3,?4)",
            params![canal_id, videos as i64, mediana as i64, avatar],
        )?;
        Ok(())
    }

    /// Canais com vídeo aprovado e sem foto guardada (para buscar a foto).
    pub fn canais_sem_avatar(&self, nota_minima: u8) -> Result<Vec<String>> {
        let mut st = self.con.prepare(
            "SELECT DISTINCT v.canal_id FROM notas n JOIN videos v ON v.id=n.video_id
             LEFT JOIN perfis p ON p.canal_id=v.canal_id
             WHERE n.nota >= ?1 AND p.avatar IS NULL",
        )?;
        let linhas = st.query_map([nota_minima as i64], |r| r.get(0))?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    pub fn definir_publicado(&self, id: &str, data: &str) -> Result<()> {
        self.con
            .execute("UPDATE videos SET publicado=?2 WHERE id=?1", params![id, data])?;
        Ok(())
    }

    pub fn definir_titulo(&self, id: &str, titulo: &str) -> Result<()> {
        self.con
            .execute("UPDATE videos SET titulo=?2 WHERE id=?1", params![id, titulo])?;
        Ok(())
    }

    pub fn definir_idioma(&self, id: &str, idioma: &str) -> Result<()> {
        self.con
            .execute("UPDATE videos SET idioma=?2 WHERE id=?1", params![id, idioma])?;
        Ok(())
    }

    pub fn marcar_erro(&self, id: &str, motivo: &str) -> Result<()> {
        self.con.execute(
            "UPDATE videos SET estado='erro', motivo=?2 WHERE id=?1",
            params![id, motivo],
        )?;
        Ok(())
    }

    pub fn canal_bloqueado(&self, canal_id: &str) -> Result<bool> {
        Ok(self
            .con
            .query_row(
                "SELECT bloqueado FROM canais WHERE canal_id=?1",
                [canal_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0)
            == 1)
    }

    /// Vídeos novos esperando a IA, revezando os temas para nenhum ficar para trás.
    /// Dentro de cada tema, primeiro os de canais que já deram nota boa.
    pub fn para_julgar(&self, limite: usize) -> Result<Vec<VideoNovo>> {
        let mut st = self.con.prepare(
            "SELECT id,titulo,canal,canal_id,duracao,views,tema,idioma,origem FROM (
               SELECT v.*, ROW_NUMBER() OVER (
                 PARTITION BY v.tema ORDER BY COALESCE(r.m, 5) DESC, v.achado_em DESC, random()
               ) AS vez
               FROM videos v
               LEFT JOIN (SELECT vv.canal_id c, AVG(n.nota) m FROM notas n JOIN videos vv ON vv.id=n.video_id GROUP BY vv.canal_id) r
                 ON r.c = v.canal_id
               WHERE v.estado='novo'
             )
             ORDER BY vez, tema
             LIMIT ?1",
        )?;
        let linhas = st.query_map([limite as i64], |r| {
            Ok(VideoNovo {
                id: r.get(0)?,
                titulo: r.get(1)?,
                canal: r.get(2)?,
                canal_id: r.get(3)?,
                duracao: r.get::<_, i64>(4)? as u64,
                views: r.get::<_, i64>(5)? as u64,
                tema: r.get(6)?,
                idioma: r.get(7)?,
                origem: r.get(8)?,
            })
        })?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn guardar_nota(
        &self,
        id: &str,
        nota: u8,
        tema: &str,
        resumo: &str,
        porque: &str,
        selos: [bool; 4],
        tinha_legenda: bool,
        modelo: &str,
        custo: f64,
    ) -> Result<()> {
        self.con.execute(
            "INSERT OR REPLACE INTO notas
             (video_id,nota,tema,resumo,porque,caca_clique,desgraca,conselho_vazio,propaganda,tinha_legenda,modelo,custo)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                id, nota as i64, tema, resumo, porque, selos[0], selos[1], selos[2], selos[3],
                tinha_legenda, modelo, custo
            ],
        )?;
        self.con
            .execute("UPDATE videos SET estado='julgado' WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn gasto_do_mes(&self) -> Result<f64> {
        Ok(self
            .con
            .query_row(
                "SELECT usd FROM gastos WHERE mes=strftime('%Y-%m','now')",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0.0))
    }

    pub fn somar_gasto(&self, usd: f64) -> Result<()> {
        self.con.execute(
            "INSERT INTO gastos (mes,usd) VALUES (strftime('%Y-%m','now'),?1)
             ON CONFLICT(mes) DO UPDATE SET usd=usd+?1",
            [usd],
        )?;
        Ok(())
    }

    /// Exemplos recentes do que a pessoa gostou (true) ou não gostou (false).
    pub fn exemplos(&self, gostou: bool, limite: usize) -> Result<Vec<Exemplo>> {
        let mut st = self.con.prepare(
            "SELECT v.titulo, v.canal, COALESCE(n.resumo,'')
             FROM opinioes o JOIN videos v ON v.id=o.video_id LEFT JOIN notas n ON n.video_id=o.video_id
             WHERE o.gostou=?1 ORDER BY o.em DESC LIMIT ?2",
        )?;
        let linhas = st.query_map(params![gostou as i64, limite as i64], |r| {
            Ok(Exemplo {
                titulo: r.get(0)?,
                canal: r.get(1)?,
                resumo: r.get(2)?,
            })
        })?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    /// Canais que merecem ser acompanhados: a pessoa gostou de pelo menos um vídeo deles.
    /// (Só a opinião da pessoa decide: a nota da IA sozinha não basta para seguir um canal.)
    pub fn canais_bons(&self) -> Result<Vec<(String, String, String)>> {
        let mut st = self.con.prepare(
            "SELECT v.canal_id, MAX(v.canal), MAX(v.tema) FROM videos v
             LEFT JOIN opinioes o ON o.video_id=v.id
             LEFT JOIN canais c ON c.canal_id=v.canal_id
             WHERE COALESCE(c.bloqueado,0)=0
             GROUP BY v.canal_id
             HAVING SUM(CASE WHEN o.gostou=1 THEN 1 ELSE 0 END) > 0
             ORDER BY COUNT(o.video_id) DESC",
        )?;
        let linhas = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    pub fn opinar(&self, id: &str, gostou: bool) -> Result<()> {
        self.con.execute(
            "INSERT OR REPLACE INTO opinioes (video_id,gostou) VALUES (?1,?2)",
            params![id, gostou as i64],
        )?;
        Ok(())
    }

    pub fn bloquear_canal(&self, id_video: &str) -> Result<()> {
        self.con.execute(
            "INSERT INTO canais (canal_id,nome,bloqueado)
             SELECT canal_id, canal, 1 FROM videos WHERE id=?1
             ON CONFLICT(canal_id) DO UPDATE SET bloqueado=1",
            [id_video],
        )?;
        Ok(())
    }

    /// Lista para a tela: vídeos aprovados, sem opinião ainda e não assistidos (ou
    /// todos, se `tudo`). `busca` filtra por título ou canal e acha também os já vistos.
    pub fn cartoes(&self, nota_minima: u8, tema: Option<&str>, tudo: bool, busca: Option<&str>) -> Result<Vec<Cartao>> {
        let sql = format!(
            "{SELECT_CARTAO}
             WHERE n.nota >= ?1 AND COALESCE(c.bloqueado,0)=0
               AND (?2 IS NULL OR n.tema=?2)
               AND (?3=1 OR o.video_id IS NULL)
               AND (?3=1 OR ?4 IS NOT NULL OR COALESCE(a.segundos,0) < 10)
               AND (?4 IS NULL OR v.titulo LIKE '%'||?4||'%' OR v.canal LIKE '%'||?4||'%')
             ORDER BY n.nota DESC, COALESCE(v.publicado,'') DESC, n.julgado_em DESC
             LIMIT 200"
        );
        let mut st = self.con.prepare(&sql)?;
        let linhas = st.query_map(params![nota_minima as i64, tema, tudo as i64, busca], ler_cartao)?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    // ---------- ordem da página inicial (ver mistura.rs)

    /// Para cada vídeo aprovado: em quantas visitas anteriores ele apareceu no alto
    /// da tela e há quantas horas a IA o aprovou. A visita atual não conta, para a
    /// ordem não mudar quando a pessoa volta de um vídeo.
    pub fn pesos(&self, visita: &str) -> Result<std::collections::HashMap<String, crate::mistura::Peso>> {
        let mut st = self.con.prepare(
            "SELECT n.video_id,
                    COALESCE(e.vezes,0) - (COALESCE(e.visita,'')=?1),
                    (julianday('now') - julianday(n.julgado_em)) * 24
             FROM notas n LEFT JOIN exibidos e ON e.video_id=n.video_id",
        )?;
        let linhas = st.query_map([visita], |r| {
            Ok((
                r.get::<_, String>(0)?,
                crate::mistura::Peso {
                    exibido: r.get::<_, i64>(1)?.max(0) as u32,
                    horas: r.get::<_, Option<f64>>(2)?.unwrap_or(1e6),
                },
            ))
        })?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    /// Anota os vídeos que apareceram no alto da tela nesta visita (uma vez por visita).
    pub fn marcar_exibidos(&self, ids: &[&str], visita: &str) -> Result<()> {
        let mut st = self.con.prepare(
            "INSERT INTO exibidos (video_id,vezes,visita) VALUES (?1,1,?2)
             ON CONFLICT(video_id) DO UPDATE SET vezes=vezes+1, visita=?2, em=datetime('now')
             WHERE visita<>?2",
        )?;
        for id in ids {
            st.execute(params![id, visita])?;
        }
        Ok(())
    }

    // ---------- o que a pessoa assistiu e guardou (não muda o gosto da IA)

    /// Guarda até onde a pessoa assistiu. `duracao` 0 mantém a que já estava.
    pub fn marcar_assistido(&self, id: &str, segundos: u64, duracao: u64) -> Result<()> {
        self.con.execute(
            "INSERT INTO assistidos (video_id,segundos,duracao)
             SELECT ?1,?2,COALESCE(NULLIF(?3,0),v.duracao) FROM videos v WHERE v.id=?1
             ON CONFLICT(video_id) DO UPDATE SET
               segundos=excluded.segundos,
               duracao=CASE WHEN ?3>0 THEN ?3 ELSE duracao END,
               em=datetime('now')",
            params![id, segundos as i64, duracao as i64],
        )?;
        Ok(())
    }

    /// Começados e não terminados (até 95%), do mais recente para o mais antigo.
    /// Vale também para os que já ganharam Gostei; "Não gostei" sai.
    pub fn continuar(&self, limite: usize) -> Result<Vec<Cartao>> {
        self.lista_por(
            "a.segundos >= 10 AND COALESCE(o.gostou,1)=1
             AND a.segundos < 0.95 * (CASE WHEN a.duracao>0 THEN a.duracao ELSE v.duracao END)",
            "a.em DESC",
            limite,
        )
    }

    pub fn historico(&self) -> Result<Vec<Cartao>> {
        self.lista_por("a.video_id IS NOT NULL", "a.em DESC", 300)
    }

    pub fn favoritos(&self) -> Result<Vec<Cartao>> {
        self.lista_por("f.video_id IS NOT NULL", "f.em DESC", 300)
    }

    pub fn curtidos(&self) -> Result<Vec<Cartao>> {
        self.lista_por("o.gostou=1", "o.em DESC", 300)
    }

    /// Listas pessoais: não olham nota nem opinião, só tiram os canais bloqueados.
    fn lista_por(&self, condicao: &str, ordem: &str, limite: usize) -> Result<Vec<Cartao>> {
        let sql = format!("{SELECT_CARTAO} WHERE COALESCE(c.bloqueado,0)=0 AND {condicao} ORDER BY {ordem} LIMIT ?1");
        let mut st = self.con.prepare(&sql)?;
        let linhas = st.query_map([limite as i64], ler_cartao)?;
        Ok(linhas.collect::<rusqlite::Result<_>>()?)
    }

    pub fn favoritar(&self, id: &str, sim: bool) -> Result<()> {
        if sim {
            self.con.execute(
                "INSERT OR IGNORE INTO favoritos (video_id) SELECT id FROM videos WHERE id=?1",
                [id],
            )?;
        } else {
            self.con.execute("DELETE FROM favoritos WHERE video_id=?1", [id])?;
        }
        Ok(())
    }

    pub fn tirar_do_historico(&self, id: &str) -> Result<()> {
        self.con.execute("DELETE FROM assistidos WHERE video_id=?1", [id])?;
        Ok(())
    }

    pub fn limpar_historico(&self) -> Result<()> {
        self.con.execute("DELETE FROM assistidos", [])?;
        Ok(())
    }

    /// Um vídeo julgado, pelo id (para a página do player).
    pub fn cartao(&self, id: &str) -> Result<Option<Cartao>> {
        Ok(self
            .con
            .query_row(&format!("{SELECT_CARTAO} WHERE v.id=?1"), [id], ler_cartao)
            .optional()?)
    }

    /// Números para o rodapé da tela e para o relatório.
    pub fn resumo(&self) -> Result<(i64, i64, i64, i64)> {
        Ok(self.con.query_row(
            "SELECT
               (SELECT COUNT(*) FROM videos),
               (SELECT COUNT(*) FROM videos WHERE estado='descartado'),
               (SELECT COUNT(*) FROM notas),
               (SELECT COUNT(*) FROM videos WHERE estado='novo')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn banco_com(ids: &[&str]) -> Banco {
        let dir = std::env::temp_dir().join(format!("garimpo-teste-{}-{}", std::process::id(), ids.join("")));
        let _ = std::fs::remove_file(&dir);
        let b = Banco::abrir(&dir).unwrap();
        for id in ids {
            b.guardar_video(&VideoNovo {
                id: id.to_string(),
                titulo: format!("Vídeo {id}"),
                canal: "Canal".into(),
                canal_id: "UC1".into(),
                duracao: 1000,
                views: 5000,
                tema: "Motos".into(),
                idioma: "pt".into(),
                origem: "busca".into(),
            })
            .unwrap();
            b.con
                .execute(
                    "INSERT INTO notas (video_id,nota,tema,resumo,porque,caca_clique,desgraca,conselho_vazio,propaganda,tinha_legenda,modelo,custo)
                     VALUES (?1,8,'Motos','r','p',0,0,0,0,1,'m',0)",
                    [id],
                )
                .unwrap();
        }
        b
    }

    #[test]
    fn continuar_assistindo() {
        let b = banco_com(&["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", "ddddddddddd"]);
        b.marcar_assistido("aaaaaaaaaaa", 300, 0).unwrap();
        b.marcar_assistido("bbbbbbbbbbb", 990, 1000).unwrap(); // quase no fim: terminou
        b.marcar_assistido("ccccccccccc", 200, 0).unwrap();
        b.marcar_assistido("zzzzzzzzzzz", 50, 0).unwrap(); // vídeo que não existe: ignora
        b.opinar("aaaaaaaaaaa", true).unwrap(); // Gostei no meio do vídeo continua aparecendo
        b.opinar("ccccccccccc", false).unwrap(); // Não gostei sai
        let ids: Vec<_> = b.continuar(10).unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, vec!["aaaaaaaaaaa"]);
        assert_eq!(b.cartao("aaaaaaaaaaa").unwrap().unwrap().visto, 300);
        assert_eq!(b.historico().unwrap().len(), 3);
        b.tirar_do_historico("aaaaaaaaaaa").unwrap();
        assert!(b.continuar(10).unwrap().is_empty());
        b.limpar_historico().unwrap();
        assert!(b.historico().unwrap().is_empty());
    }

    #[test]
    fn favoritos_e_gostei() {
        let b = banco_com(&["eeeeeeeeeee", "fffffffffff"]);
        b.favoritar("eeeeeeeeeee", true).unwrap();
        b.favoritar("eeeeeeeeeee", true).unwrap();
        assert!(b.cartao("eeeeeeeeeee").unwrap().unwrap().favorito);
        assert_eq!(b.favoritos().unwrap().len(), 1);
        b.favoritar("eeeeeeeeeee", false).unwrap();
        assert!(b.favoritos().unwrap().is_empty());
        b.opinar("fffffffffff", true).unwrap();
        assert_eq!(b.curtidos().unwrap()[0].id, "fffffffffff");
        // Favoritar não mexe na opinião (o gosto da IA continua igual).
        b.favoritar("fffffffffff", true).unwrap();
        assert_eq!(b.cartao("fffffffffff").unwrap().unwrap().opiniao, Some(1));
    }

    #[test]
    fn assistido_sai_da_lista_e_exibido_conta_uma_vez_por_visita() {
        let b = banco_com(&["ggggggggggg", "hhhhhhhhhhh"]);
        assert_eq!(b.cartoes(7, None, false, None).unwrap().len(), 2);
        b.marcar_assistido("ggggggggggg", 30, 1000).unwrap();
        let ids: Vec<String> = b.cartoes(7, None, false, None).unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, ["hhhhhhhhhhh"]);
        // A busca ainda acha o que já foi visto.
        assert_eq!(b.cartoes(7, None, false, Some("ggg")).unwrap().len(), 1);

        b.marcar_exibidos(&["hhhhhhhhhhh"], "visita1").unwrap();
        b.marcar_exibidos(&["hhhhhhhhhhh"], "visita1").unwrap();
        // Na mesma visita não pesa (a ordem não muda ao voltar de um vídeo).
        assert_eq!(b.pesos("visita1").unwrap()["hhhhhhhhhhh"].exibido, 0);
        assert_eq!(b.pesos("visita2").unwrap()["hhhhhhhhhhh"].exibido, 1);
        b.marcar_exibidos(&["hhhhhhhhhhh"], "visita2").unwrap();
        assert_eq!(b.pesos("visita3").unwrap()["hhhhhhhhhhh"].exibido, 2);
        assert!(b.pesos("visita3").unwrap()["hhhhhhhhhhh"].horas < 1.0);
    }
}
