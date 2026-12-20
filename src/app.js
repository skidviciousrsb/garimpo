// Garimpo: tudo o que dá para fazer na própria tela, sem esperar o servidor.
// Clicar num vídeo abre a página dele (/ver/...), com a coluna "A seguir".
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

  // Voltou do vídeo pelo botão "voltar": o navegador mostraria a página guardada,
  // sem o vídeo novo em "Continuar assistindo". Recarrega para ficar em dia.
  window.addEventListener('pageshow', (e) => { if (e.persisted && pagina !== 'ver') location.reload(); });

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
    try { sessionStorage.setItem('garimpo:ultimo', JSON.stringify({ id: v.id, s, dur: Math.floor(v.dur || 0), t: Date.now() })); } catch {}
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
  // Voltou de um vídeo: o último ponto salvo pode chegar ao servidor um instante
  // depois desta página. Se o vídeo ainda não aparece em "Continuar assistindo",
  // recarrega uma vez.
  if (listaCompleta) {
    try {
      const u = JSON.parse(sessionStorage.getItem('garimpo:ultimo') || 'null');
      sessionStorage.removeItem('garimpo:ultimo');
      const falta = u && Date.now() - u.t < 30000 && u.s >= 10 && (!u.dur || u.s < u.dur * 0.95)
        && !document.querySelector(`#continuar .cartao[data-id="${CSS.escape(u.id)}"]`);
      if (falta) setTimeout(() => location.reload(), 300);
    } catch {}
  }
  if (listaCompleta && campo) {
    campo.addEventListener('input', filtrar);
    campo.form.addEventListener('submit', (e) => { e.preventDefault(); filtrar(); campo.blur(); });
  }

  filtrar();
})();
