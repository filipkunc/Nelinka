interface CampaignState {
  mode: 'playing' | 'paused' | 'menu' | 'won';
  index: number;
  campaignName: string | null;
  chapters: { title: string; subtitle: string; description: string }[];
  progress: { current: number; completed: boolean[]; best_treats: number[]; secrets: boolean[] };
  rescued: number;
  ducks: number;
  treats: number;
  totalTreats: number;
  key: boolean;
  performanceOpen: boolean;
  bones: boolean;
}
interface Window {
  nelinkaCampaign: {
    actions: number[];
    bits: number;
    latched: number;
    readonly english: boolean;
    readonly muted: boolean;
    storageError(): void;
    update(state: CampaignState): void;
  };
}

(() => {
  'use strict';
  const $ = (id: string) => document.getElementById(id)!;
  let current: CampaignState | undefined, cardsSignature = '';
  let muted = false;
  try { muted = localStorage.getItem('nelinka-campaign-muted') === 'true'; } catch {}
  let english = false;
  try { english = localStorage.getItem('nelinka-language') === 'en'; } catch {}
  const tr = (cs: string, en: string) => english ? en : cs;
  function soundLabel() {
    $('sound-icon').textContent = muted ? '♩' : '♪';
    $('sound-text').textContent = muted ? tr(' Vypnuto', ' Muted') : tr(' Zvuk', ' Sound');
    $('sound').setAttribute('aria-pressed', String(muted));
    $('sound').ariaLabel = muted ? tr('Zapnout zvuk', 'Enable sound') : tr('Vypnout zvuk', 'Mute sound');
  }
  function language() {
    document.documentElement.lang = tr('cs', 'en');
    $('language').textContent = tr('English', 'Čeština');
    $('language').lang = tr('en', 'cs');
    document.querySelectorAll<HTMLElement>('[data-en]').forEach(node => {
      node.dataset.cs ??= node.textContent!;
      node.textContent = tr(node.dataset.cs, node.dataset.en!);
    });
    document.querySelectorAll<HTMLElement>('[data-label]').forEach(node => {
      node.dataset.original ??= node.getAttribute('aria-label')!;
      node.setAttribute('aria-label', tr(node.dataset.original, node.dataset.label!));
    });
    soundLabel();
    if (!$('notice').hidden) player.storageError();
    if (current) player.update(current);
  }
  $('language').onclick = () => {
    english = !english;
    try { localStorage.setItem('nelinka-language', tr('cs', 'en')); } catch {}
    language();
    window.dispatchEvent(new Event('nelinka-language'));
  };
  $('sound').onclick = () => { muted = !muted; soundLabel(); try { localStorage.setItem('nelinka-campaign-muted', String(muted)); } catch {} $('glcanvas').focus(); };
  const held = new Map<number | string, number>();
  const player: Window['nelinkaCampaign'] = {
    get english() { return english; },
    actions: [], bits: 0, latched: 0,
    get muted() { return muted; },
    storageError() {
      $('notice').hidden = false;
      $('notice').textContent = tr('Prohlížeč nemůže uložit postup. Hra pokračuje, ale po zavření se postup může ztratit.', 'This browser cannot save progress. You can keep playing, but progress may be lost when you close the game.');
    },
    update(state) {
      const changedMode = current?.mode !== state.mode;
      current = state;
      if (new URLSearchParams(location.search).has('custom') && !state.campaignName) {
        $('overlay').hidden = false;
        $('title').textContent = tr('Kampaň není dostupná', 'Campaign unavailable');
        $('description').textContent = tr('Otevři editor a spusť kampaň znovu. V této kartě není platná vlastní kampaň.', 'Open the workshop and choose Play campaign again. This tab has no valid custom campaign.');
        for (const id of ['continue', 'next', 'restart', 'menu', 'chapters', 'hud', 'touch']) $(id).hidden = true;
        return;
      }
      $('overlay').hidden = state.mode === 'playing';
      $('hud').hidden = state.mode !== 'playing';
      $('touch').hidden = state.mode !== 'playing';
      $('chapter').textContent = state.chapters[state.index].title;
      $('stats').textContent = `${tr('Kachňátka', 'Ducklings')} ${state.rescued}/${state.ducks}  ·  ${tr('Pamlsky', 'Treats')} ${state.treats}/${state.totalTreats}  ·  ${tr('Klíč', 'Key')} ${state.key ? '✓' : '—'}`;
      $('stats-compact').textContent = `🦆 ${state.rescued}/${state.ducks} · 🍪 ${state.treats}/${state.totalTreats} · 🔑 ${state.key ? '✓' : '—'}`;
      $('stats-compact').parentElement!.setAttribute('aria-label', `${$('chapter').textContent}. ${$('stats').textContent}`);
      $('bones').hidden = state.mode !== 'paused';
      $('bones').setAttribute('aria-pressed', String(state.bones));
      $('bones').textContent = tr('Kosti', 'Bones') + ' (F8): ' + (state.bones ? tr('zapnuté', 'on') : tr('vypnuté', 'off'));
      $('performance').hidden = state.mode !== 'paused';
      $('performance').setAttribute('aria-pressed', String(!!state.performanceOpen));
      const status = state.performanceOpen ? tr('zapnutý', 'on') : tr('vypnutý', 'off');
      $('performance').textContent = `${tr('Výkon', 'Performance')} (F10): ${status}`;
      const menu = state.mode === 'menu', won = state.mode === 'won';
      const chapter = state.chapters[state.index];
      if (menu) {
        $('title').textContent = state.campaignName || 'Nelinka';
        $('description').textContent = state.campaignName
          ? tr('Vlastní dobrodružství · vyberte kapitolu.', 'Custom adventure · choose a chapter.')
          : tr('Pět cest lesem a pod zemí, malí kamarádi a jedna odvážná fenka. Kam se dnes vydáme?', 'Five paths through the forest and underground, a few little friends and one brave pup. Where shall we go today?');
      } else if (won) {
        $('title').textContent = state.index === state.chapters.length - 1
          ? tr('Všichni jsou doma!', 'Everyone’s home!')
          : tr('Hurá, jsme doma!', 'Hooray, we’re home!');
        $('description').textContent = tr(
          `${chapter.title} je za námi. Zachráněná kachňátka: ${state.rescued}/${state.ducks}. Pamlsky: ${state.treats}/${state.totalTreats}.`,
          `${chapter.title} complete. Ducklings rescued: ${state.rescued}/${state.ducks}. Treats: ${state.treats}/${state.totalTreats}.`);
      } else {
        $('title').textContent = tr('Chvilka na oddech', 'Taking a break');
        $('description').textContent = chapter.description;
      }
      $('continue').hidden = won;
      $('continue').textContent = menu
        ? `${tr('Pokračovat', 'Continue')} · ${state.chapters[state.progress.current].title}`
        : tr('Pokračovat ve hře', 'Resume game');
      $('next').hidden = !won || state.index === state.chapters.length - 1;
      $('restart').hidden = menu;
      $('menu').hidden = menu;
      $('chapters').hidden = !menu;
      const signature = JSON.stringify([english, state.chapters, state.progress.completed, state.progress.best_treats, state.progress.secrets]);
      if (signature !== cardsSignature) {
        cardsSignature = signature;
        $('chapters').replaceChildren(...state.chapters.map((chapter, i) => {
          const card = document.createElement('button');
          card.className = `chapter${state.progress.completed[i] ? ' done' : ''}`;
          card.dataset.level = String(i);
          const number = document.createElement('span'); number.className = 'number'; number.textContent = `0${i + 1}${state.progress.completed[i] ? ' ✓' : ''}`;
          const title = document.createElement('strong'); title.textContent = chapter.title;
          const subtitle = document.createElement('small'); subtitle.textContent = state.progress.completed[i] ? `${state.progress.best_treats[i]} ${tr('pamlsků', state.progress.best_treats[i] === 1 ? 'treat' : 'treats')}${state.progress.secrets[i] ? tr(' · tajemství nalezeno', ' · secret found') : ''}` : chapter.subtitle;
          card.append(number, title, subtitle); card.onclick = () => action(10 + i);
          return card;
        }));
      }
      if (changedMode) {
        clearInput();
        if (state.mode === 'playing') $('glcanvas').focus();
        else (won && state.index < state.chapters.length - 1 ? $('next') : won ? $('menu') : $('continue')).focus({preventScroll: true});
      }
    }
  };
  window.nelinkaCampaign = player;
  language();
  function clearInput() { held.clear(); player.bits = 0; player.latched = 0; bits(); }
  function action(value: number) { clearInput(); player.actions.push(value); }
  document.querySelectorAll<HTMLButtonElement>('[data-action]').forEach(button => button.onclick = () => action(Number(button.dataset.action)));
  function bits() {
    player.bits = [...held.values()].reduce((a, b) => a | b, 0);
    document.querySelectorAll<HTMLButtonElement>('[data-bit]').forEach(button => button.classList.toggle('held', !!(player.bits & Number(button.dataset.bit))));
  }
  document.querySelectorAll<HTMLButtonElement>('[data-bit]').forEach(button => {
    button.addEventListener('pointerdown', event => {
      event.preventDefault(); button.setPointerCapture(event.pointerId);
      held.set(event.pointerId, Number(button.dataset.bit)); player.latched |= Number(button.dataset.bit) & 12; bits();
    });
    for (const name of ['pointerup', 'pointercancel', 'lostpointercapture'] as const) button.addEventListener(name, event => { held.delete(event.pointerId); bits(); });
  });
  const keys: Record<string, number> = {ArrowLeft: 1, KeyA: 1, ArrowRight: 2, KeyD: 2, Space: 4, ArrowUp: 4, KeyW: 4, KeyE: 8, ArrowDown: 32, ShiftLeft: 128, ShiftRight: 128};
  window.addEventListener('keydown', event => {
    if (event.code === 'Escape' && !event.repeat) { if (current?.mode === 'playing') action(5); else if (current?.mode === 'paused') action(2); }
    if (current?.mode === 'playing' && keys[event.code]) { event.preventDefault(); held.set(event.code, keys[event.code]); if (!event.repeat) player.latched |= keys[event.code] & 12; bits(); }
  }, {capture: true});
  window.addEventListener('keyup', event => { held.delete(event.code); bits(); }, {capture: true});
  function suspend() { clearInput(); if (current?.mode === 'playing') action(5); }
  window.addEventListener('blur', suspend);
  document.addEventListener('visibilitychange', () => { if (document.hidden) suspend(); });
})();
