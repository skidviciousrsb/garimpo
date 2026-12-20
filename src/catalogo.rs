//! Assuntos prontos para a pessoa escolher na primeira tela, com buscas
//! em português e em inglês. Quem quiser outro assunto escreve o seu.

pub struct Assunto {
    pub id: &'static str,
    pub pt: &'static str,
    pub en: &'static str,
    pub buscas_pt: &'static [&'static str],
    pub buscas_en: &'static [&'static str],
}

impl Assunto {
    pub fn nome(&self, lingua: &str) -> &'static str {
        if lingua == "en" { self.en } else { self.pt }
    }
}

macro_rules! assunto {
    ($id:literal, $pt:literal, $en:literal, [$($bp:literal),*], [$($be:literal),*]) => {
        Assunto { id: $id, pt: $pt, en: $en, buscas_pt: &[$($bp),*], buscas_en: &[$($be),*] }
    };
}

pub const ASSUNTOS: &[Assunto] = &[
    assunto!("motos", "Motos", "Motorcycles",
        ["avaliação de motocicleta", "viagem de moto documentário", "mecânica de moto explicada"],
        ["motorcycle review ride", "motorcycle travel documentary", "motorcycle engine explained"]),
    assunto!("carros", "Carros", "Cars",
        ["avaliação de carro teste completo", "história do automóvel"],
        ["car review in depth", "how car engines work", "automotive history documentary"]),
    assunto!("tecnologia", "Tecnologia", "Technology",
        ["tecnologia explicada", "análise técnica de aparelho"],
        ["technology explained deep dive", "engineering explained", "tech teardown"]),
    assunto!("ciencia", "Ciência", "Science",
        ["divulgação científica", "física explicada", "astronomia"],
        ["science explained", "physics explained", "space science documentary"]),
    assunto!("filmes", "Filmes", "Movies",
        ["análise de filme", "crítica de cinema ensaio"],
        ["film analysis video essay", "how this movie was made", "cinematography breakdown"]),
    assunto!("viagens", "Viagens", "Travel",
        ["documentário de viagem", "vlog de viagem cultura local"],
        ["travel documentary", "slow travel vlog culture", "travel film"]),
    assunto!("espaco", "Espaço", "Space",
        ["astronomia explicada", "exploração espacial documentário"],
        ["astronomy explained", "space exploration documentary", "rocket launch explained"]),
    assunto!("historia", "História", "History",
        ["documentário de história", "história explicada"],
        ["history documentary", "history explained"]),
    assunto!("natureza", "Natureza", "Nature",
        ["documentário de natureza", "vida selvagem documentário"],
        ["wildlife documentary", "nature documentary"]),
    assunto!("culinaria", "Culinária", "Cooking",
        ["técnica de cozinha explicada", "comida de rua documentário", "receita do zero"],
        ["cooking technique explained", "street food documentary", "recipe from scratch"]),
    assunto!("aviacao", "Aviação", "Aviation",
        ["aviação explicada", "voo de piloto vlog"],
        ["aviation explained", "pilot flight vlog", "how airplanes work"]),
    assunto!("engenharia", "Engenharia", "Engineering",
        ["engenharia explicada", "como é feito na fábrica"],
        ["engineering explained", "how it's made factory", "infrastructure explained"]),
    assunto!("feito-a-mao", "Feito à mão", "Making things",
        ["marcenaria projeto", "restauração passo a passo", "oficina construção"],
        ["woodworking project", "restoration process", "workshop build"]),
    assunto!("programacao", "Programação", "Programming",
        ["programação explicada", "projeto de programação"],
        ["programming explained", "computer science explained", "coding project build"]),
    assunto!("musica", "Música", "Music",
        ["análise musical", "como foi gravado o disco"],
        ["music theory explained", "making of album", "how this song was made"]),
    assunto!("arquitetura", "Arquitetura", "Architecture",
        ["arquitetura explicada", "casa tour arquiteto"],
        ["architecture explained", "house tour architect", "design explained"]),
    assunto!("fotografia", "Fotografia", "Photography",
        ["fotografia técnica explicada", "bastidores de filmagem"],
        ["photography technique", "filmmaking behind the scenes", "photo documentary"]),
    assunto!("aventura", "Aventura", "Outdoors",
        ["expedição aventura documentário", "trilha acampamento"],
        ["outdoor adventure documentary", "hiking expedition film", "sailing vlog"]),
    assunto!("arte", "Arte", "Art",
        ["história da arte", "processo de pintura"],
        ["art history explained", "painting process"]),
    assunto!("games", "Games", "Video games",
        ["história dos videogames", "análise de jogo"],
        ["video game history", "game design analysis"]),
    assunto!("esportes", "Esportes", "Sports",
        ["documentário de esporte", "análise tática"],
        ["sports documentary", "tactical analysis"]),
];

/// Acha o assunto pronto pelo nome, em qualquer das duas línguas.
pub fn pelo_nome(nome: &str) -> Option<&'static Assunto> {
    let n = nome.trim().to_lowercase();
    ASSUNTOS.iter().find(|a| a.pt.to_lowercase() == n || a.en.to_lowercase() == n)
}
