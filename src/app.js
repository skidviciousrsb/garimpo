// Garimpo: tudo o que dá para fazer na própria tela, sem esperar o servidor.
// O vídeo toca direto do YouTube para o seu navegador; o servidor só recebe
// as opiniões e o ponto em que você parou, em segundo plano.
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const ler = (id) => { try { return JSON.parse($(id)?.textContent || '{}'); } catch { return {}; } };
  const dados = ler('dados');
  // Frases na língua da tela (vêm junto com a página).
  const frases = ler('frases');
  const pagina = document.querySelector('[data-pagina]')?.dataset.pagina || '';
  const grade = document.querySelector('main.grade');
  const nada = $('nada');
  const cartoesDe = (id) => [...document.querySelectorAll(`.cartao[data-id="${CSS.escape(id)}"]`)];

  function postar(url, campos) {
    return fetch(url, {
      method: 'POST',
      body: new URLSearchParams(campos),
      headers: { 'X-Garimpo': '1' },
      keepalive: true,
    });
  }

  // Fecha o menu de três pontos ao tocar fora dele.
  document.addEventListener('click', (e) => {
    document.querySelectorAll('details.menu[open]').forEach((d) => {
      if (!d.contains(e.target)) d.removeAttribute('open');
    });
  });

  // ---------- aviso curto no pé da tela

  let tempoAviso;
  function aviso(texto) {
    if (!texto) return;
    let el = $('aviso');
    if (!el) {
      el = document.createElement('div');
      el.id = 'aviso';
      el.className = 'aviso';
      el.setAttribute('role', 'status');
      document.body.append(el);
    }
    el.textContent = texto;
    el.classList.add('visivel');
    clearTimeout(tempoAviso);
    tempoAviso = setTimeout(() => el.classList.remove('visivel'), 3000);
  }

  // ---------- onde você parou: o player conta o segundo, a tela guarda

  const YT = 'https://www.youtube-nocookie.com';
  let vendo = null; // { iframe, id, tempo, dur, enviado, ouvindo, ultimo, espera }

  // Começa de onde parou; se já tinha visto quase tudo, começa do início.
  function pontoDePartida(visto, dur) {
    if (visto >= 10 && (!dur || visto < dur * 0.95)) return Math.max(0, Math.floor(visto) - 2);
    return 0;
  }

  function tocar(iframe, id, visto, dur) {
    parar();
    const v = { iframe, id, tempo: visto || 0, dur: dur || 0, enviado: Math.floor(visto || 0), ouvindo: false, ultimo: Date.now(), espera: 0 };
    vendo = v;
    const inicio = pontoDePartida(visto || 0, dur || 0);
    iframe.onload = () => {
      // Pede ao player para contar o tempo (é o que a biblioteca oficial do YouTube faz).
      let n = 0;
      clearInterval(v.espera);
      v.espera = setInterval(() => {
        if (v.ouvindo || vendo !== v || ++n > 60) { clearInterval(v.espera); return; }
        iframe.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: 1, channel: 'widget' }), YT);
      }, 250);
    };
    iframe.src = `${YT}/embed/${encodeURIComponent(id)}?rel=0&modestbranding=1&autoplay=1&playsinline=1`
      + `&enablejsapi=1&origin=${encodeURIComponent(location.origin)}${inicio ? `&start=${inicio}` : ''}`;
  }

  window.addEventListener('message', (e) => {
    const v = vendo;
    if (!v || e.origin !== YT || e.source !== v.iframe.contentWindow) return;
    let d;
    try { d = typeof e.data === 'string' ? JSON.parse(e.data) : e.data; } catch { return; }
    v.ouvindo = true;
    const info = d?.info;
    if (!info || typeof info !== 'object') return;
    if (typeof info.duration === 'number' && info.duration > 0) v.dur = info.duration;
    if (typeof info.currentTime === 'number') v.tempo = info.currentTime;
    // 0 = terminou, 2 = pausado: guarda na hora. Tocando: a cada 10 segundos.
    if (info.playerState === 0 && v.dur) v.tempo = v.dur;
    if (info.playerState === 0 || info.playerState === 2 || Date.now() - v.ultimo > 10000) guardar();
  });

  function guardar() {
    const v = vendo;
    if (!v) return;
    v.ultimo = Date.now();
    const s = Math.floor(v.tempo);
    if (s < 1 || Math.abs(s - v.enviado) < 1) return;
    v.enviado = s;
    const info = dados[v.id];
    if (info) { info.visto = s; if (v.dur) info.dur = Math.floor(v.dur); }
    desenharBarra(v.id, s, v.dur || info?.dur || 0);
    postar('/progresso', { id: v.id, s: String(s), d: String(Math.floor(v.dur || 0)) }).catch(() => {});
  }

  function parar() {
    if (!vendo) return;
    guardar();
    clearInterval(vendo.espera);
    vendo.iframe.onload = null;
    vendo = null;
  }

  // Fechou a aba, trocou de app ou recarregou: guarda antes de sair.
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') guardar(); });
  window.addEventListener('pagehide', guardar);

  // Barra dourada embaixo da capa, em todo lugar onde o vídeo aparece.
  function desenharBarra(id, s, dur) {
    const capas = [
      ...cartoesDe(id).map((c) => c.querySelector('.capa')),
      ...document.querySelectorAll(`.lado[href="/ver/${CSS.escape(id)}"] .capa-p`),
    ].filter(Boolean);
    for (const capa of capas) {
      let barra = capa.querySelector('.barra');
      if (!s || !dur) { barra?.remove(); continue; }
      if (!barra) {
        barra = document.createElement('span');
        barra.className = 'barra';
        barra.append(document.createElement('span'));
        capa.append(barra);
      }
      barra.firstChild.style.width = `${Math.min(100, Math.max(2, (s * 100) / dur))}%`;
    }
  }

  // Página do vídeo aberta direto (/ver/...): o player começa de onde parou.
  const playerDireto = $('v-player');
  if (playerDireto) tocar(playerDireto, playerDireto.dataset.id, +playerDireto.dataset.visto || 0, +playerDireto.dataset.dur || 0);

  // ---------- favoritos

  function marcarFavorito(id, sim) {
    if (dados[id]) dados[id].favorito = sim;
    // Menus de três pontos do mesmo vídeo.
    document.querySelectorAll('form[data-acao="favoritar"]').forEach((f) => {
      if (f.querySelector('[name=id]')?.value !== id) return;
      f.querySelector('[name=sim]').value = sim ? '0' : '1';
      const rotulo = f.querySelector('span');
      const pilula = f.querySelector('.pilula');
      if (pilula) {
        pilula.classList.toggle('marcado', sim);
        pilula.setAttribute('aria-pressed', String(sim));
        if (rotulo) rotulo.textContent = sim ? frases.favoritado : frases.favoritar;
      } else if (rotulo) {
        rotulo.textContent = sim ? frases.tirar_favorito : frases.salvar_favorito;
      }
    });
    aviso(sim ? frases.aviso_favoritado : frases.aviso_desfavoritado);
  }

  // ---------- página do vídeo aberta direto: botões gravam sem recarregar
  // (recarregar faria o vídeo voltar ao começo).

  document.querySelectorAll('form.no-lugar').forEach((f) => {
    f.addEventListener('submit', (e) => {
      e.preventDefault();
      const campos = new FormData(f);
      const acao = f.dataset.acao;
      fetch(f.action, { method: 'POST', body: new URLSearchParams(campos), headers: { 'X-Garimpo': '1' } }).then((r) => {
        if (!r.ok) throw new Error();
        if (acao === 'bloquear') { location.href = '/'; return; }
        if (acao === 'favoritar') { marcarFavorito(campos.get('id'), campos.get('sim') === '1'); return; }
        document.querySelectorAll('.par form.no-lugar .pilula').forEach((b) => {
          const marcado = b.closest('form') === f;
          b.classList.toggle('marcado', marcado);
          b.setAttribute('aria-pressed', String(marcado));
        });
      }).catch(() => aviso(frases.sem_conexao));
    });
  });

  // ---------- "Limpar todo o histórico" pede confirmação

  document.querySelector('form.limpar')?.addEventListener('submit', (e) => {
    if (!confirm(frases.confirmar_limpar)) e.preventDefault();
  });

  if (!grade) return; // página do vídeo aberta direto: o resto não se aplica

  const cartoes = () => [...grade.querySelectorAll('.cartao')];

  // ---------- opiniões e menu de três pontos, em segundo plano

  function enviar(acao, id) {
    const campos = { id };
    let url = '/opiniao';
    if (acao === 'bloquear') url = '/bloquear';
    else campos.gostou = acao === 'gostei' ? '1' : '0';
    if (dados[id] && acao !== 'bloquear') dados[id].opiniao = acao === 'gostei' ? 1 : 0;
    return postar(url, campos).catch(() => aviso(frases.sem_conexao));
  }

  function tirar(cartao) {
    if (!cartao) return;
    cartao.classList.add('saindo');
    setTimeout(() => {
      const fileira = cartao.closest('.prateleira');
      cartao.remove();
      if (fileira && !fileira.querySelector('.cartao')) fileira.remove();
      filtrar();
    }, 200);
  }

  function aplicar(acao, id) {
    const info = dados[id];
    if (acao === 'nao') { enviar(acao, id); cartoesDe(id).forEach(tirar); }
    if (acao === 'bloquear') {
      enviar(acao, id);
      if (info) {
        document.querySelectorAll('.cartao').forEach((c) => { if (c.dataset.canal === info.canal_id) tirar(c); });
        aviso(frases.canal_bloqueado.replace('{canal}', info.canal));
      }
    }
  }

  // Menu de três pontos: favoritar, não tenho interesse, nunca mais este canal,
  // remover do histórico.
  document.querySelectorAll('form.rapido').forEach((f) => {
    f.addEventListener('submit', (e) => {
      e.preventDefault();
      f.closest('details')?.removeAttribute('open');
      const id = f.querySelector('[name=id]').value;
      const acao = f.dataset.acao;
      if (acao === 'favoritar') {
        const sim = f.querySelector('[name=sim]').value === '1';
        postar('/favorito', { id, sim: sim ? '1' : '0' }).then((r) => {
          if (!r.ok) throw new Error();
          marcarFavorito(id, sim);
          if (!sim && pagina === 'favoritos') cartoesDe(id).forEach(tirar);
        }).catch(() => aviso(frases.sem_conexao));
        return;
      }
      if (acao === 'tirar-historico') {
        postar('/historico/tirar', { id }).then((r) => {
          if (!r.ok) throw new Error();
          if (dados[id]) dados[id].visto = 0;
          if (pagina === 'historico') cartoesDe(id).forEach(tirar);
          else cartoesDe(id).filter((c) => c.closest('.prateleira')).forEach(tirar);
          desenharBarra(id, 0, 0);
        }).catch(() => aviso(frases.sem_conexao));
        return;
      }
      aplicar(acao, id);
    });
  });

  // ---------- temas e busca, filtrando na tela (só na página inicial)

  let tema = new URLSearchParams(location.search).get('tema') || '';
  const campo = pagina === 'inicio' ? document.querySelector('.busca input') : null;

  function filtrar() {
    const q = (campo?.value || '').trim().toLowerCase();
    let visiveis = 0;
    for (const c of cartoes()) {
      const info = dados[c.dataset.id] || {};
      const okTema = !tema || c.dataset.tema === tema;
      const okBusca = !q || `${info.titulo} ${info.canal}`.toLowerCase().includes(q);
      c.hidden = !(okTema && okBusca);
      if (!c.hidden) visiveis++;
    }
    if (nada) nada.hidden = visiveis > 0;
    // "Continuar assistindo" só aparece sem filtro.
    const prateleira = $('continuar');
    if (prateleira) prateleira.hidden = !!(tema || q);
  }

  // A página traz a lista inteira só quando foi aberta sem filtro; com filtro, deixa como veio.
  const listaCompleta = pagina === 'inicio' && !location.search;
  document.querySelectorAll('.chip').forEach((chip) => {
    chip.addEventListener('click', (e) => {
      if (!listaCompleta) return;
      e.preventDefault();
      tema = chip.dataset.tema || '';
      document.querySelectorAll('.chip').forEach((x) => {
        const ativo = x === chip;
        x.classList.toggle('ativo', ativo);
        if (ativo) x.setAttribute('aria-current', 'page'); else x.removeAttribute('aria-current');
      });
      history.replaceState(history.state, '', tema ? `/?tema=${encodeURIComponent(tema)}` : '/');
      filtrar();
      window.scrollTo({ top: 0 });
    });
  });
  if (listaCompleta && campo) {
    campo.addEventListener('input', filtrar);
    campo.form.addEventListener('submit', (e) => { e.preventDefault(); filtrar(); campo.blur(); });
  }

  // ---------- o vídeo, por cima da lista

  const teatro = $('teatro');
  const player = $('t-player');
  let atual = null;

  function abrir(id, empilhar = true) {
    const info = dados[id];
    if (!info) return false;
    atual = id;
    $('t-titulo').textContent = info.titulo;
    $('t-canal').textContent = info.canal;
    $('t-tema').textContent = info.idioma ? `${info.tema} · ${info.idioma}` : info.tema;
    $('t-meta').textContent = info.meta;
    $('t-resumo').textContent = info.resumo;
    $('t-porque').textContent = `${frases.por_que} ${info.porque}`;
    $('t-abrir').href = `https://www.youtube.com/watch?v=${id}`;
    const foto = cartoesDe(id)[0]?.querySelector('.avatar');
    $('t-avatar').replaceChildren(foto ? foto.cloneNode(true) : '');
    $('t-avatar').firstChild?.classList?.add('grande');
    // Botões mostram o que você já marcou neste vídeo.
    teatro.querySelectorAll('[data-acao]').forEach((b) => {
      const a = b.dataset.acao;
      const marcado = (a === 'gostei' && info.opiniao === 1) || (a === 'nao' && info.opiniao === 0) || (a === 'favoritar' && !!info.favorito);
      b.classList.toggle('marcado', marcado);
      if (b.hasAttribute('aria-pressed')) b.setAttribute('aria-pressed', String(marcado));
      if (a === 'favoritar') b.querySelector('span').textContent = marcado ? frases.favoritado : frases.favoritar;
    });
    tocar(player, id, info.visto || 0, info.dur || 0);
    teatro.hidden = false;
    document.body.classList.add('sem-rolar');
    teatro.scrollTop = 0;
    if (empilhar) history.pushState({ garimpo: id }, '', `/ver/${id}`);
    $('t-fechar').focus({ preventScroll: true });
    return true;
  }

  function fechar(voltar = true) {
    if (!teatro || teatro.hidden) return;
    parar();
    player.src = 'about:blank';
    teatro.hidden = true;
    document.body.classList.remove('sem-rolar');
    const id = atual;
    atual = null;
    if (voltar && history.state?.garimpo) history.back();
    cartoesDe(id)[0]?.querySelector('a.abrir')?.focus({ preventScroll: true });
  }

  document.addEventListener('click', (e) => {
    const link = e.target.closest('.cartao a.abrir');
    if (!link || !teatro || e.ctrlKey || e.metaKey || e.shiftKey || e.button !== 0) return;
    const id = link.closest('.cartao')?.dataset.id;
    if (id && abrir(id)) e.preventDefault();
  });

  if (!teatro) { filtrar(); return; }

  $('t-fechar').addEventListener('click', () => fechar());
  teatro.addEventListener('click', (e) => { if (e.target === teatro) fechar(); });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') fechar(); });
  // Botão "voltar" do celular ou do navegador fecha o vídeo.
  window.addEventListener('popstate', (e) => {
    if (e.state?.garimpo) abrir(e.state.garimpo, false);
    else fechar(false);
  });

  teatro.querySelectorAll('[data-acao]').forEach((b) => {
    b.addEventListener('click', () => {
      if (!atual) return;
      const acao = b.dataset.acao;
      const id = atual;
      if (acao === 'gostei' || acao === 'nao') {
        teatro.querySelectorAll('.par [data-acao]').forEach((x) => {
          const marcado = x === b;
          x.classList.toggle('marcado', marcado);
          x.setAttribute('aria-pressed', String(marcado));
        });
        enviar(acao, id);
        // Na página inicial, o vídeo sai da lista só quando a janela fechar,
        // para não pular nada na tela. "Continuar assistindo" fica como está.
        if (pagina === 'inicio') {
          const cartao = grade.querySelector(`.cartao[data-id="${CSS.escape(id)}"]`);
          if (cartao) cartao.dataset.sair = '1';
        }
        return;
      }
      if (acao === 'favoritar') {
        const sim = !dados[id]?.favorito;
        postar('/favorito', { id, sim: sim ? '1' : '0' }).then((r) => {
          if (!r.ok) throw new Error();
          marcarFavorito(id, sim);
          b.classList.toggle('marcado', sim);
          b.setAttribute('aria-pressed', String(sim));
          b.querySelector('span').textContent = sim ? frases.favoritado : frases.favoritar;
          const cartao = grade.querySelector(`.cartao[data-id="${CSS.escape(id)}"]`);
          if (pagina === 'favoritos' && cartao) { if (sim) delete cartao.dataset.sair; else cartao.dataset.sair = '1'; }
        }).catch(() => aviso(frases.sem_conexao));
        return;
      }
      if (acao === 'bloquear') {
        fechar();
        aplicar('bloquear', id);
      }
    });
  });

  // Ao fechar a janela, tira da lista os vídeos que já receberam opinião.
  new MutationObserver(() => {
    if (teatro.hidden) cartoes().filter((c) => c.dataset.sair).forEach(tirar);
  }).observe(teatro, { attributes: true, attributeFilter: ['hidden'] });

  filtrar();
})();
