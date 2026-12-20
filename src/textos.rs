//! Textos da tela em português e em inglês.

pub struct Textos {
    pub html_lang: &'static str,
    pub inicio: &'static str,
    pub pesquisar: &'static str,
    pub pesquisar_dica: &'static str,
    pub ajustes: &'static str,
    pub temas: &'static str,
    pub tudo: &'static str,
    pub nada_novo: &'static str,
    pub nada_busca: &'static str,
    pub nada: &'static str,
    /// {julgados}, {fila}, {gasto}, {teto}
    pub rodape: &'static str,
    pub gostei: &'static str,
    pub nao_gostei: &'static str,
    pub nunca_mais: &'static str,
    pub abrir_youtube: &'static str,
    pub sem_interesse: &'static str,
    pub mais_opcoes: &'static str,
    pub fechar: &'static str,
    pub video: &'static str,
    /// {nota}
    pub nota: &'static str,
    pub por_que: &'static str,
    pub a_seguir: &'static str,
    pub proximos: &'static str,
    pub sem_conexao: &'static str,
    /// {canal}
    pub canal_bloqueado: &'static str,
    pub procurando: &'static str,
    // Primeira tela e ajustes
    pub boas_vindas: &'static str,
    pub boas_vindas_texto: &'static str,
    pub lingua_tela: &'static str,
    pub idiomas_videos: &'static str,
    pub idiomas_dica: &'static str,
    pub assuntos: &'static str,
    pub assuntos_dica: &'static str,
    pub outro_assunto: &'static str,
    pub outro_nome: &'static str,
    pub outro_palavras: &'static str,
    pub outro_dica: &'static str,
    pub gosto: &'static str,
    pub gosto_dica: &'static str,
    pub salvar: &'static str,
    pub comecar: &'static str,
    pub falta_assunto: &'static str,
    pub falta_idioma: &'static str,
    pub sem_login: &'static str,
    // Perfis, entrada e senha
    pub entrar: &'static str,
    pub quem_assiste: &'static str,
    pub nome: &'static str,
    pub senha: &'static str,
    pub trocar: &'static str,
    pub conta: &'static str,
    pub nome_perfil: &'static str,
    pub senha_atual: &'static str,
    pub senha_nova: &'static str,
    pub senha_dica: &'static str,
    pub perfis: &'static str,
    pub perfis_dica: &'static str,
    pub novo_perfil: &'static str,
    /// {nome}
    pub senha_de: &'static str,
    pub sem_nome: &'static str,
    pub erro_senha: &'static str,
    pub erro_muitas: &'static str,
    pub erro_senha_curta: &'static str,
    pub erro_senha_atual: &'static str,
    pub erro_nome_repetido: &'static str,
    pub erro_nome_falta: &'static str,
    pub erro_sua_senha: &'static str,
    // Assistir: progresso, histórico, favoritos
    pub continuar: &'static str,
    pub historico: &'static str,
    pub favoritos: &'static str,
    pub curtidos: &'static str,
    pub titulo_curtidos: &'static str,
    pub menu_principal: &'static str,
    pub favoritar: &'static str,
    pub favoritado: &'static str,
    pub salvar_favorito: &'static str,
    pub tirar_favorito: &'static str,
    pub aviso_favoritado: &'static str,
    pub aviso_desfavoritado: &'static str,
    pub tirar_historico: &'static str,
    pub limpar_historico: &'static str,
    pub confirmar_limpar: &'static str,
    pub vazio_historico: &'static str,
    pub vazio_favoritos: &'static str,
    pub vazio_curtidos: &'static str,
    pub assistido: &'static str,
    pub guia_inicio: &'static str,
}

pub const PT: Textos = Textos {
    html_lang: "pt-BR",
    inicio: "Garimpo, início",
    pesquisar: "Pesquisar",
    pesquisar_dica: "Pesquisar nos vídeos garimpados",
    ajustes: "Ajustes",
    temas: "Temas",
    tudo: "Tudo",
    nada_novo: "Nada novo por aqui agora.",
    nada_busca: "Nada encontrado com essa busca.",
    nada: "Nada encontrado.",
    rodape: "{julgados} vídeos avaliados pela IA · {fila} na fila · gasto do mês US$ {gasto} de {teto}",
    gostei: "Gostei",
    nao_gostei: "Não gostei",
    nunca_mais: "Nunca mais este canal",
    abrir_youtube: "Abrir no YouTube",
    sem_interesse: "Não tenho interesse",
    mais_opcoes: "Mais opções",
    fechar: "Fechar",
    video: "Vídeo",
    nota: "nota {nota} de 10",
    por_que: "Por que entrou:",
    a_seguir: "A seguir",
    proximos: "Próximos",
    sem_conexao: "Sem conexão com o Garimpo. Tente de novo.",
    canal_bloqueado: "Canal {canal} bloqueado.",
    procurando: "Procurando vídeos dos seus assuntos. Os primeiros aparecem em alguns minutos: volte daqui a pouco.",
    boas_vindas: "Do que você gosta?",
    boas_vindas_texto: "Escolha os assuntos e os idiomas. O Garimpo procura vídeos sobre eles, a IA assiste por você e só mostra o que vale o seu tempo.",
    lingua_tela: "Língua da tela",
    idiomas_videos: "Idiomas dos vídeos",
    idiomas_dica: "Vídeos em outros idiomas ficam de fora.",
    assuntos: "Assuntos",
    assuntos_dica: "Marque quantos quiser. Dá para mudar depois, em Ajustes.",
    outro_assunto: "Outro assunto",
    outro_nome: "Nome",
    outro_palavras: "O que procurar no YouTube (separe por vírgula)",
    outro_dica: "Exemplo: nome Xadrez; procurar: análise de partida de xadrez, chess game analysis",
    gosto: "Conte do que você gosta (opcional)",
    gosto_dica: "A IA lê isto antes de dar nota. Exemplo: gosto de quem mostra na prática; não quero polêmica.",
    salvar: "Salvar",
    comecar: "Começar",
    falta_assunto: "Escolha pelo menos um assunto.",
    falta_idioma: "Escolha pelo menos um idioma.",
    sem_login: "Não precisa de conta nem de login no YouTube.",
    entrar: "Entrar",
    quem_assiste: "Quem está assistindo?",
    nome: "Nome",
    senha: "Senha",
    trocar: "Trocar de perfil",
    conta: "Seu perfil",
    nome_perfil: "Nome do perfil (é o seu nome na hora de entrar)",
    senha_atual: "Senha atual",
    senha_nova: "Senha nova (deixe em branco para não mudar)",
    senha_dica: "Com senha, o Garimpo pede nome e senha uma vez em cada aparelho e depois lembra. Use pelo menos 8 caracteres.",
    perfis: "Perfis",
    perfis_dica: "Cada perfil tem os próprios assuntos, gostos e canais. O gasto com a IA é somado num teto só.",
    novo_perfil: "Novo perfil",
    senha_de: "Senha nova de {nome} (deixe em branco para não mudar)",
    sem_nome: "Sem nome",
    erro_senha: "Nome ou senha não conferem.",
    erro_muitas: "Muitas tentativas erradas. Espere 15 minutos e tente de novo.",
    erro_senha_curta: "A senha precisa de pelo menos 8 caracteres.",
    erro_senha_atual: "A senha atual não confere.",
    erro_nome_repetido: "Já existe um perfil com esse nome.",
    erro_nome_falta: "Dê um nome ao perfil antes de pôr senha: o nome é usado para entrar.",
    erro_sua_senha: "Ponha primeiro a sua própria senha, em Seu perfil.",
    continuar: "Continuar assistindo",
    historico: "Histórico",
    favoritos: "Favoritos",
    curtidos: "Gostei",
    titulo_curtidos: "Vídeos com Gostei",
    menu_principal: "Menu principal",
    favoritar: "Favoritar",
    favoritado: "Favoritado",
    salvar_favorito: "Salvar nos favoritos",
    tirar_favorito: "Tirar dos favoritos",
    aviso_favoritado: "Salvo nos favoritos",
    aviso_desfavoritado: "Tirado dos favoritos",
    tirar_historico: "Remover do histórico",
    limpar_historico: "Limpar todo o histórico",
    confirmar_limpar: "Apagar todo o histórico deste perfil? Os favoritos e os Gostei continuam.",
    vazio_historico: "Nada aqui ainda. Os vídeos que você assistir aparecem aqui, com o ponto em que parou.",
    vazio_favoritos: "Nenhum favorito ainda. Toque em Favoritar num vídeo para guardar aqui.",
    vazio_curtidos: "Nenhum vídeo com Gostei ainda.",
    assistido: "Assistido",
    guia_inicio: "Início",
};

pub const EN: Textos = Textos {
    html_lang: "en",
    inicio: "Garimpo, home",
    pesquisar: "Search",
    pesquisar_dica: "Search your curated videos",
    ajustes: "Settings",
    temas: "Topics",
    tudo: "All",
    nada_novo: "Nothing new here right now.",
    nada_busca: "No videos match that search.",
    nada: "Nothing found.",
    rodape: "{julgados} videos reviewed by the AI · {fila} in line · spent this month US$ {gasto} of {teto}",
    gostei: "Like",
    nao_gostei: "Dislike",
    nunca_mais: "Never show this channel",
    abrir_youtube: "Open on YouTube",
    sem_interesse: "Not interested",
    mais_opcoes: "More options",
    fechar: "Close",
    video: "Video",
    nota: "score {nota} of 10",
    por_que: "Why it's here:",
    a_seguir: "Up next",
    proximos: "Up next",
    sem_conexao: "Can't reach Garimpo. Please try again.",
    canal_bloqueado: "Channel {canal} blocked.",
    procurando: "Looking for videos on your topics. The first ones show up in a few minutes: check back soon.",
    boas_vindas: "What do you enjoy?",
    boas_vindas_texto: "Pick your topics and languages. Garimpo searches for videos about them, the AI watches for you, and only what is worth your time shows up.",
    lingua_tela: "Interface language",
    idiomas_videos: "Video languages",
    idiomas_dica: "Videos in other languages are left out.",
    assuntos: "Topics",
    assuntos_dica: "Pick as many as you like. You can change them later in Settings.",
    outro_assunto: "Another topic",
    outro_nome: "Name",
    outro_palavras: "What to search for on YouTube (comma separated)",
    outro_dica: "Example: name Chess; search for: chess game analysis, chess history",
    gosto: "Tell us what you like (optional)",
    gosto_dica: "The AI reads this before scoring. Example: I like people who show it in practice; no drama.",
    salvar: "Save",
    comecar: "Start",
    falta_assunto: "Pick at least one topic.",
    falta_idioma: "Pick at least one language.",
    sem_login: "No YouTube account or sign-in needed.",
    entrar: "Sign in",
    quem_assiste: "Who's watching?",
    nome: "Name",
    senha: "Password",
    trocar: "Switch profile",
    conta: "Your profile",
    nome_perfil: "Profile name (you sign in with it)",
    senha_atual: "Current password",
    senha_nova: "New password (leave blank to keep it)",
    senha_dica: "With a password, Garimpo asks for name and password once on each device and then remembers. Use at least 8 characters.",
    perfis: "Profiles",
    perfis_dica: "Each profile has its own topics, taste and channels. AI spending is added up under one cap.",
    novo_perfil: "New profile",
    senha_de: "New password for {nome} (leave blank to keep it)",
    sem_nome: "No name",
    erro_senha: "Wrong name or password.",
    erro_muitas: "Too many wrong attempts. Wait 15 minutes and try again.",
    erro_senha_curta: "The password needs at least 8 characters.",
    erro_senha_atual: "The current password doesn't match.",
    erro_nome_repetido: "There is already a profile with that name.",
    erro_nome_falta: "Give the profile a name before setting a password: the name is used to sign in.",
    erro_sua_senha: "Set your own password first, under Your profile.",
    continuar: "Continue watching",
    historico: "History",
    favoritos: "Favorites",
    curtidos: "Liked",
    titulo_curtidos: "Liked videos",
    menu_principal: "Main menu",
    favoritar: "Favorite",
    favoritado: "Favorited",
    salvar_favorito: "Save to favorites",
    tirar_favorito: "Remove from favorites",
    aviso_favoritado: "Saved to favorites",
    aviso_desfavoritado: "Removed from favorites",
    tirar_historico: "Remove from history",
    limpar_historico: "Clear all history",
    confirmar_limpar: "Clear all watch history for this profile? Favorites and likes stay.",
    vazio_historico: "Nothing here yet. Videos you watch show up here, with the point where you stopped.",
    vazio_favoritos: "No favorites yet. Tap Favorite on a video to keep it here.",
    vazio_curtidos: "No liked videos yet.",
    assistido: "Watched",
    guia_inicio: "Home",
};

pub fn de(lingua: &str) -> &'static Textos {
    if lingua == "en" { &EN } else { &PT }
}

/// Nome do idioma de um vídeo, para mostrar ao lado das visualizações.
/// Fica vazio quando o vídeo está na mesma língua da tela.
pub fn nome_idioma(codigo: &str, lingua: &str) -> String {
    if codigo == lingua || codigo == "?" || codigo.is_empty() {
        return String::new();
    }
    let (pt, en) = match codigo {
        "pt" => ("português", "Portuguese"),
        "en" => ("inglês", "English"),
        "es" => ("espanhol", "Spanish"),
        "fr" => ("francês", "French"),
        "de" => ("alemão", "German"),
        "it" => ("italiano", "Italian"),
        "ja" => ("japonês", "Japanese"),
        outro => {
            let o = super::web::esc(outro);
            return if lingua == "en" { format!(" · language {o}") } else { format!(" · idioma {o}") };
        }
    };
    // Espaço que não quebra: "em inglês" nunca fica partido em duas linhas.
    if lingua == "en" { format!(" · in\u{a0}{en}") } else { format!(" · em\u{a0}{pt}") }
}

pub fn visualizacoes(n: u64, lingua: &str) -> String {
    let en = lingua == "en";
    let numero = |x: f64| {
        let s = if x >= 10.0 { format!("{x:.0}") } else { format!("{x:.1}") };
        let s = s.trim_end_matches(".0").to_string();
        if en { s } else { s.replace('.', ",") }
    };
    if en {
        return match n {
            0 => "no views".into(),
            1 => "1 view".into(),
            n if n < 1_000 => format!("{n} views"),
            n if n < 1_000_000 => format!("{}K views", numero(n as f64 / 1_000.0)),
            n if n < 1_000_000_000 => format!("{}M views", numero(n as f64 / 1_000_000.0)),
            n => format!("{}B views", numero(n as f64 / 1_000_000_000.0)),
        };
    }
    match n {
        0 => "sem visualizações".into(),
        1 => "1 visualização".into(),
        n if n < 1_000 => format!("{n} visualizações"),
        n if n < 1_000_000 => format!("{} mil visualizações", numero(n as f64 / 1_000.0)),
        n if n < 1_000_000_000 => format!("{} mi de visualizações", numero(n as f64 / 1_000_000.0)),
        n => format!("{} bi de visualizações", numero(n as f64 / 1_000_000_000.0)),
    }
}

/// "há 3 dias" ou "3 days ago", a partir de quantos dias se passaram.
pub fn ha_quanto(dias: i64, lingua: &str) -> String {
    if lingua == "en" {
        let p = |n: i64, s: &str| if n == 1 { format!("1 {s} ago") } else { format!("{n} {s}s ago") };
        return match dias {
            0 => "today".into(),
            1 => "yesterday".into(),
            d if d < 7 => p(d, "day"),
            d if d < 30 => p(d / 7, "week"),
            d if d < 365 => p((d / 30).max(1), "month"),
            d => p(d / 365, "year"),
        };
    }
    match dias {
        0 => "hoje".into(),
        1 => "ontem".into(),
        d if d < 7 => format!("há {d} dias"),
        d if d < 14 => "há 1 semana".into(),
        d if d < 30 => format!("há {} semanas", d / 7),
        d if d < 60 => "há 1 mês".into(),
        d if d < 365 => format!("há {} meses", d / 30),
        d if d < 730 => "há 1 ano".into(),
        d => format!("há {} anos", d / 365),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn duas_linguas() {
        assert_eq!(visualizacoes(1_500, "pt"), "1,5 mil visualizações");
        assert_eq!(visualizacoes(1_500, "en"), "1.5K views");
        assert_eq!(visualizacoes(1_200_000, "en"), "1.2M views");
        assert_eq!(ha_quanto(3, "en"), "3 days ago");
        assert_eq!(ha_quanto(8, "en"), "1 week ago");
        assert_eq!(ha_quanto(3, "pt"), "há 3 dias");
        assert_eq!(nome_idioma("en", "en"), "");
        assert_eq!(nome_idioma("pt", "en"), " · in\u{a0}Portuguese");
        assert_eq!(nome_idioma("en", "pt"), " · em\u{a0}inglês");
    }
}
