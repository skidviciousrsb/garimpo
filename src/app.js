// Garimpo: tudo o que dá para fazer na própria tela, sem esperar o servidor.
// O vídeo toca direto do YouTube para o seu navegador; o servidor só recebe
// as opiniões, em segundo plano.
(() => {
  'use strict';

  // Fecha o menu de três pontos ao tocar fora dele.
  document.addEventListener('click', (e) => {
    document.querySelectorAll('details.menu[open]').forEach((d) => {
      if (!d.contains(e.target)) d.removeAttribute('open');
    });
  });

  // Página do vídeo aberta direto: Gostei e Não gostei gravam em segundo plano,
  // sem recarregar a página (recarregar faria o vídeo voltar ao começo).
  document.querySelectorAll('form.no-lugar').forEach((f) => {
    f.addEventListener('submit', (e) => {
      e.preventDefault();
      const corpo = new URLSearchParams(new FormData(f));
      fetch(f.action, { method: 'POST', body: corpo, headers: { 'X-Garimpo': '1' } }).then(() => {
        if (f.dataset.acao === 'bloquear') { location.href = '/'; return; }
        document.querySelectorAll('form.no-lugar .pilula').forEach((b) => {
          const marcado = b.closest('form') === f;
          if (b.closest('.par')) {
            b.classList.toggle('marcado', marcado);
            b.setAttribute('aria-pressed', String(marcado));
          }
        });
      });
    });
  });

  const fonte = document.getElementById('dados');
  if (!fonte) return; // página do vídeo aberta direto: o resto não se aplica
  const dados = JSON.parse(fonte.textContent);
  // Frases na língua da tela (vêm junto com a página).
  const frases = JSON.parse(document.getElementById('frases')?.textContent || '{}');
  const grade = document.querySelector('.grade');
  const nada = document.getElementById('nada');
  const cartoes = () => [...grade.querySelectorAll('.cartao')];

  // ---------- opiniões, em segundo plano

  function enviar(acao, id) {
    const corpo = new URLSearchParams({ id });
    let url = '/opiniao';
    if (acao === 'bloquear') url = '/bloquear';
    else corpo.set('gostou', acao === 'gostei' ? '1' : '0');
    return fetch(url, { method: 'POST', body: corpo, headers: { 'X-Garimpo': '1' } }).catch(() => {
      aviso(frases.sem_conexao);
    });
  }

  function tirar(cartao) {
    if (!cartao) return;
    cartao.classList.add('saindo');
    setTimeout(() => { cartao.remove(); filtrar(); }, 200);
  }

  function aplicar(acao, id) {
    enviar(acao, id);
    const info = dados[id];
    if (acao === 'nao') tirar(grade.querySelector(`.cartao[data-id="${id}"]`));
    if (acao === 'bloquear' && info) {
      cartoes().filter((c) => c.dataset.canal === info.canal_id).forEach(tirar);
      aviso(frases.canal_bloqueado.replace('{canal}', info.canal));
    }
  }

  // Menu de três pontos: "Não tenho interesse" e "Nunca mais este canal".
  document.querySelectorAll('form.rapido').forEach((f) => {
    f.addEventListener('submit', (e) => {
      e.preventDefault();
      f.closest('details')?.removeAttribute('open');
      aplicar(f.dataset.acao, f.querySelector('[name=id]').value);
    });
  });

  // ---------- temas e busca, filtrando na tela

  let tema = new URLSearchParams(location.search).get('tema') || '';
  const campo = document.querySelector('.busca input');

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
  }

  // A página traz a lista inteira só quando foi aberta sem filtro; com filtro, deixa como veio.
  const listaCompleta = !location.search;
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

  const teatro = document.getElementById('teatro');
  const player = document.getElementById('t-player');
  const $ = (id) => document.getElementById(id);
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
    const foto = grade.querySelector(`.cartao[data-id="${id}"] .avatar`);
    $('t-avatar').replaceChildren(foto ? foto.cloneNode(true) : '');
    $('t-avatar').firstChild?.classList?.add('grande');
    teatro.querySelectorAll('[data-acao]').forEach((b) => {
      b.classList.remove('marcado');
      b.setAttribute('aria-pressed', 'false');
    });
    player.src = `https://www.youtube-nocookie.com/embed/${id}?rel=0&modestbranding=1&autoplay=1&playsinline=1`;
    teatro.hidden = false;
    document.body.classList.add('sem-rolar');
    teatro.scrollTop = 0;
    if (empilhar) history.pushState({ garimpo: id }, '', `/ver/${id}`);
    $('t-fechar').focus({ preventScroll: true });
    return true;
  }

  function fechar(voltar = true) {
    if (teatro.hidden) return;
    player.src = 'about:blank';
    teatro.hidden = true;
    document.body.classList.remove('sem-rolar');
    const id = atual;
    atual = null;
    if (voltar && history.state?.garimpo) history.back();
    grade.querySelector(`.cartao[data-id="${id}"] a.abrir`)?.focus({ preventScroll: true });
  }

  grade.addEventListener('click', (e) => {
    const link = e.target.closest('a.abrir');
    if (!link || e.ctrlKey || e.metaKey || e.shiftKey || e.button !== 0) return;
    const id = link.closest('.cartao')?.dataset.id;
    if (id && abrir(id)) e.preventDefault();
  });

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
      if (acao === 'gostei' || acao === 'nao') {
        teatro.querySelectorAll('.par [data-acao]').forEach((x) => {
          const marcado = x === b;
          x.classList.toggle('marcado', marcado);
          x.setAttribute('aria-pressed', String(marcado));
        });
        enviar(acao, atual);
        // O vídeo some da lista só quando a janela fechar, para não pular nada na tela.
        const cartao = grade.querySelector(`.cartao[data-id="${atual}"]`);
        if (cartao) cartao.dataset.sair = '1';
        return;
      }
      if (acao === 'bloquear') {
        const id = atual;
        fechar();
        aplicar('bloquear', id);
      }
    });
  });

  // Ao fechar a janela, tira da lista os vídeos que já receberam opinião.
  new MutationObserver(() => {
    if (teatro.hidden) cartoes().filter((c) => c.dataset.sair).forEach(tirar);
  }).observe(teatro, { attributes: true, attributeFilter: ['hidden'] });

  // ---------- aviso curto no pé da tela

  let tempo;
  function aviso(texto) {
    let el = document.getElementById('aviso');
    if (!el) {
      el = document.createElement('div');
      el.id = 'aviso';
      el.className = 'aviso';
      el.setAttribute('role', 'status');
      document.body.append(el);
    }
    el.textContent = texto;
    el.classList.add('visivel');
    clearTimeout(tempo);
    tempo = setTimeout(() => el.classList.remove('visivel'), 3000);
  }

  filtrar();
})();
