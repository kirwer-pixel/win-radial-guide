import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { PALETTES, SHORTCUT_COLORS, SHORTCUT_ICONS, TRANSLATIONS } from './i18n.js';

const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');
const WIN11_ONLY_LETTERS = new Set(['J', 'N', 'W', 'Z']);
let isWin11 = true;

let currentSettings = {
  hold_duration_ms: 400,
  language: 'ru',
  blur_px: 18,
  theme: 'light',
  position: 'right',
  palette: 'colorful',
  icon_style: 'color',
};

const appEl = document.getElementById('app');
const bgBlurImg = document.getElementById('bg-blur-img');
const raysSvg = document.getElementById('rays-svg');
const cardsLayer = document.getElementById('cards-layer');
const btnTheme = document.getElementById('btn-theme');

const settingsModal = document.getElementById('settings-modal');
const settingsTitleEl = document.getElementById('settings-title');
const labelHoldMsEl = document.getElementById('label-hold-ms');
const labelLanguageEl = document.getElementById('label-language');
const inputHoldMs = document.getElementById('input-hold-ms');
const valHoldMs = document.getElementById('val-hold-ms');
const selectLanguage = document.getElementById('select-language');
const selectPalette = document.getElementById('select-palette');
const selectIconStyle = document.getElementById('select-icon-style');
const chkAutostart = document.getElementById('chk-autostart');
const btnCloseSettings = document.getElementById('btn-close-settings');
const centerDefault = document.getElementById('center-default');
const centerPreview = document.getElementById('center-preview');
const previewIcon = document.getElementById('preview-icon');
const previewCombo = document.getElementById('preview-combo');
const previewDesc = document.getElementById('preview-desc');

function buildRadialMenu() {
  raysSvg.innerHTML = '';
  cardsLayer.innerHTML = '';

  const cx = 315;
  const cy = 315;
  const radius = 225;
  const total = LETTERS.length;
  const t = TRANSLATIONS[currentSettings.language] || TRANSLATIONS.ru;
  const activePalette = PALETTES[currentSettings.palette] || SHORTCUT_COLORS;

  LETTERS.forEach((letter, index) => {
    const angle = (index / total) * Math.PI * 2 - Math.PI / 2;
    const x = cx + Math.cos(angle) * radius;
    const y = cy + Math.sin(angle) * radius;
    const color = activePalette[letter] || SHORTCUT_COLORS[letter];

    const isUnsupported = !isWin11 && WIN11_ONLY_LETTERS.has(letter);

    const line = document.createElementNS('http://www.w3.org/2000/svg', 'line');
    line.setAttribute('x1', cx);
    line.setAttribute('y1', cy);
    line.setAttribute('x2', x.toFixed(1));
    line.setAttribute('y2', y.toFixed(1));
    line.setAttribute('stroke', isUnsupported ? '#94a3b8' : color);
    line.setAttribute('stroke-width', '2');
    line.setAttribute('stroke-opacity', isUnsupported ? '0.25' : '0.45');
    line.style.setProperty('--ray-delay', `${index * 12}ms`);
    line.classList.add('radial-ray');
    line.dataset.letter = letter;
    raysSvg.appendChild(line);

    const card = document.createElement('button');
    card.className = `shortcut-card ${isUnsupported ? 'unsupported' : ''}`;
    card.dataset.index = index;
    card.dataset.letter = letter;
    card.style.setProperty('--x', `${x.toFixed(1)}px`);
    card.style.setProperty('--y', `${y.toFixed(1)}px`);
    card.style.setProperty('--accent', color);
    card.style.setProperty('--delay', `${index * 12}ms`);

    card.innerHTML = `
      <span class="card-letter">${letter}</span>
      <span class="card-icon">${SHORTCUT_ICONS[letter]}</span>
      <span class="card-combo">Win + ${letter}</span>
      <span class="card-desc">${t.shortcuts[letter] || ''}</span>
    `;

    card.addEventListener('mouseenter', () => applyFishEye(index, letter));
    card.addEventListener('mouseleave', () => clearFishEye());
    card.addEventListener('click', () => {
      invoke('trigger_win_shortcut', { letter });
    });

    cardsLayer.appendChild(card);
  });
}

function applyFishEye(activeIndex, activeLetter) {
  const cards = cardsLayer.querySelectorAll('.shortcut-card');
  const total = cards.length;
  cards.forEach((card, idx) => {
    const dist = Math.min(Math.abs(idx - activeIndex), total - Math.abs(idx - activeIndex));
    if (dist === 0) {
      card.style.setProperty('--scale', '1.42');
      card.style.zIndex = '30';
      card.classList.add('hovered');
    } else if (dist === 1) {
      card.style.setProperty('--scale', '1.14');
      card.style.zIndex = '20';
      card.classList.remove('hovered');
    } else if (dist === 2) {
      card.style.setProperty('--scale', '1.02');
      card.style.zIndex = '10';
      card.classList.remove('hovered');
    } else {
      card.style.setProperty('--scale', '0.92');
      card.style.zIndex = '1';
      card.classList.remove('hovered');
    }
  });

  raysSvg.querySelectorAll('.radial-ray').forEach((ray) => {
    if (ray.dataset.letter === activeLetter) {
      ray.setAttribute('stroke-width', '4.5');
      ray.setAttribute('stroke-opacity', '1');
    } else {
      ray.setAttribute('stroke-width', '1.5');
      ray.setAttribute('stroke-opacity', '0.2');
    }
  });

  const t = TRANSLATIONS[currentSettings.language] || TRANSLATIONS.ru;
  const activePalette = PALETTES[currentSettings.palette] || SHORTCUT_COLORS;
  const color = activePalette[activeLetter] || SHORTCUT_COLORS[activeLetter];
  previewIcon.textContent = SHORTCUT_ICONS[activeLetter];
  previewCombo.textContent = `Win + ${activeLetter}`;
  previewCombo.style.color = color;
  previewDesc.textContent = t.shortcuts[activeLetter] || '';
  centerDefault.classList.add('hidden');
  centerPreview.classList.remove('hidden');
}

function clearFishEye() {
  cardsLayer.querySelectorAll('.shortcut-card').forEach((card) => {
    card.style.setProperty('--scale', '1');
    card.style.zIndex = '5';
    card.classList.remove('hovered');
  });
  raysSvg.querySelectorAll('.radial-ray').forEach((ray) => {
    ray.setAttribute('stroke-width', '2');
    ray.setAttribute('stroke-opacity', '0.45');
  });
  centerPreview.classList.add('hidden');
  centerDefault.classList.remove('hidden');
}

function applyLocalization() {
  const t = TRANSLATIONS[currentSettings.language] || TRANSLATIONS.ru;
  settingsTitleEl.textContent = t.ui.settingsTitle;
  labelHoldMsEl.textContent = t.ui.holdLabel;
  labelLanguageEl.textContent = t.ui.langLabel;
  valHoldMs.textContent = `${inputHoldMs.value} ${t.ui.ms}`;
  buildRadialMenu();
}

function openSettings() {
  inputHoldMs.value = currentSettings.hold_duration_ms;
  selectLanguage.value = currentSettings.language;
  selectPalette.value = currentSettings.palette || 'colorful';
  selectIconStyle.value = currentSettings.icon_style || 'color';
  invoke('get_autostart').then((v) => { chkAutostart.checked = !!v; }).catch(() => {});
  const t = TRANSLATIONS[currentSettings.language] || TRANSLATIONS.ru;
  valHoldMs.textContent = `${inputHoldMs.value} ${t.ui.ms}`;
  settingsModal.classList.remove('hidden');
}

function closeSettings() {
  settingsModal.classList.add('hidden');
}

function applyThemeAndBlur() {
  const isDark = currentSettings.theme === 'dark';
  appEl.dataset.theme = isDark ? 'dark' : 'light';
  appEl.dataset.palette = currentSettings.palette || 'colorful';
  appEl.dataset.iconStyle = currentSettings.icon_style || 'color';
  btnTheme.textContent = isDark ? '☀️' : '🌙';
  appEl.style.setProperty('--bg-alpha', '0.50');
}

btnTheme.onclick = async () => {
  currentSettings.theme = currentSettings.theme === 'dark' ? 'light' : 'dark';
  applyThemeAndBlur();
  await invoke('save_settings', { settings: currentSettings });
};

document.getElementById('center-win-key').addEventListener('mousedown', (e) => {
  if (e.button === 0) {
    getCurrentWindow().startDragging().then(() => invoke('save_window_position')).catch(() => {});
  }
});

appEl.addEventListener('mousedown', (e) => {
  if (e.button === 0 && (e.target === appEl || e.target.id === 'radial-stage' || e.target.id === 'cards-layer')) {
    getCurrentWindow().startDragging().then(() => invoke('save_window_position')).catch(() => {});
  }
});

document.getElementById('btn-settings').onclick = openSettings;
document.getElementById('btn-close').onclick = () => invoke('hide_window');
btnCloseSettings.onclick = closeSettings;
settingsModal.onclick = (e) => {
  if (e.target === settingsModal) closeSettings();
};

async function saveCurrentSettings() {
  await invoke('save_settings', { settings: currentSettings });
}

inputHoldMs.oninput = () => {
  const t = TRANSLATIONS[currentSettings.language] || TRANSLATIONS.ru;
  valHoldMs.textContent = `${inputHoldMs.value} ${t.ui.ms}`;
  currentSettings.hold_duration_ms = Number(inputHoldMs.value);
  saveCurrentSettings();
};

selectLanguage.onchange = () => {
  currentSettings.language = selectLanguage.value;
  applyLocalization();
  saveCurrentSettings();
};

chkAutostart.onchange = () => {
  invoke('set_autostart', { enabled: chkAutostart.checked }).catch(() => {});
};

document.getElementById('btn-github').onclick = () => {
  invoke('open_github').catch(() => {});
};

selectPalette.onchange = () => {
  currentSettings.palette = selectPalette.value;
  applyThemeAndBlur();
  buildRadialMenu();
  saveCurrentSettings();
};

selectIconStyle.onchange = () => {
  currentSettings.icon_style = selectIconStyle.value;
  applyThemeAndBlur();
  saveCurrentSettings();
};

async function init() {
  try {
    isWin11 = await invoke('is_windows_11');
  } catch {
    isWin11 = true;
  }
  try {
    currentSettings = await invoke('get_settings');
  } catch {
    currentSettings = { hold_duration_ms: 400, language: 'ru', blur_px: 18, theme: 'light' };
  }
  applyThemeAndBlur();
  applyLocalization();

  await listen('overlay-bg', (event) => {
    if (event.payload) {
      bgBlurImg.src = event.payload;
    }
  });

  await listen('overlay-show', (event) => {
    appEl.classList.remove('hidden');
    appEl.classList.add('visible');
    if (event.payload === true) {
      openSettings();
    } else {
      closeSettings();
    }
  });

  await listen('overlay-hide', () => {
    appEl.classList.remove('visible');
    appEl.classList.add('hidden');
    closeSettings();
  });
}

init();
