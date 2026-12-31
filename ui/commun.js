export const { invoke } = window.__TAURI__.core;
// Écoute propre à cette fenêtre : sinon elle reçoit aussi les événements des autres.
const ici = window.__TAURI__.webviewWindow.getCurrentWebviewWindow();
export const ecouter = (n, f) => ici.listen(n, e => f(e.payload));
export const $ = s => document.querySelector(s);
export const calme = matchMedia('(prefers-reduced-motion:reduce)').matches;
export const el = (tag, classe = '', texte = '') => { const e = document.createElement(tag); e.className = classe; if (texte) e.textContent = texte; return e; };
export const simplifier = s => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[_-]/g, ' ').trim();
export const animer = (e, k, duree = 380) => calme ? null : e.animate(k, { duration: duree, easing: 'cubic-bezier(.22,.8,.2,1)' });

/** Ressort amorti : garde sa vitesse quand la cible change en route. */
export class Ressort {
  constructor(x, raideur = 320, frein = 28) { this.x = this.cible = x; this.v = 0; this.r = raideur; this.f = frein; }
  pas(dt) {
    if (calme) { this.x = this.cible; return false; }
    for (let t = Math.min(dt, .05); t > 0; t -= .004) { const h = Math.min(t, .004); this.v += (this.r * (this.cible - this.x) - this.f * this.v) * h; this.x += this.v * h; }
    if (Math.abs(this.v) < .02 && Math.abs(this.cible - this.x) < .02) { this.x = this.cible; this.v = 0; return false; }
    return true;
  }
}
/** Boucle qui ne tourne que tant que quelque chose bouge. */
export function boucle(f) {
  let en = false, avant = 0;
  const tour = t => { const dt = avant ? (t - avant) / 1000 : .016; avant = t; if (f(dt)) requestAnimationFrame(tour); else { en = false; avant = 0; } };
  return () => { if (!en) { en = true; requestAnimationFrame(tour); } };
}
/** Change un texte en faisant rouler seulement les caractères qui changent. */
export function rouler(e, texte) {
  if (e.dataset.v === texte) return;
  const avant = e.dataset.v ?? ''; e.dataset.v = texte;
  e.setAttribute('aria-label', texte);
  e.replaceChildren(...[...texte].map((c, i) => {
    const s = el('span', '', c); s.style.display = 'inline-block'; s.style.whiteSpace = 'pre';
    if (avant && avant.at(i - texte.length) !== c) animer(s, { translate: ['0 .55em', '0 0'], opacity: [.1, 1] }, 280);
    return s;
  }));
}
/** Les thèmes. `mode` : clair, sombre, ou celui de Windows ; `teinte` colore les icônes « Mono ». */
export const THEMES = {
  brise: { nom: 'Brise', fond: 'linear-gradient(135deg,#f4f7fb 50%,#20242c 50%)', teinte: '#8cc4ff' },
  clair: { nom: 'Clair', mode: 'clair', fond: '#f4f7fb', teinte: '#ffffff' },
  minuit: { nom: 'Minuit', mode: 'sombre', fond: '#0b0d11', teinte: '#ffffff' },
  sahel: { nom: 'Sahel', mode: 'sombre', fond: 'linear-gradient(160deg,#f0a04b,#7a2f12)', teinte: '#ffc58a' },
  lagune: { nom: 'Lagune', mode: 'sombre', fond: 'linear-gradient(160deg,#5fe0c4,#0a4a4a)', teinte: '#8ff0da' },
};
export let apparence = { theme: 'brise', icones: 'tuiles', bureau: 'verre', fond: '', fond_nuit: '' };
/** Le fond animé à montrer maintenant : celui du jour, celui de la nuit (19 h à 7 h), ou rien. */
export const fondDe = (a, h = new Date().getHours()) => a.fond && (h >= 19 || h < 7) && a.fond_nuit || a.fond;
const nuit = matchMedia('(prefers-color-scheme:dark)');
let prevenir = () => {};
function appliquer(a) {
  apparence = a; const r = document.documentElement, t = THEMES[a.theme] ?? THEMES.brise;
  r.dataset.theme = a.theme; r.dataset.mode = t.mode ?? (nuit.matches ? 'sombre' : 'clair');
  document.querySelectorAll('img[data-app]').forEach(i => poserIcone(i, i.dataset.app));
  prevenir(a);
}
export const surApparence = f => { prevenir = f; f(apparence); };
nuit.addEventListener('change', () => appliquer(apparence));
ecouter('apparence', appliquer); invoke('apparence').then(appliquer);

const cache = new Map();
/** Icône au style du thème ; les fichiers gardent la leur. */
export function poserIcone(img, id, fichier = false) {
  const style = fichier ? 'origine' : 'bureau' in img.dataset ? apparence.bureau : apparence.icones, teinte = (THEMES[apparence.theme] ?? THEMES.brise).teinte, cle = [style, style === 'mono' ? teinte : '', id].join('|');
  if (!fichier) img.dataset.app = id;
  img.dataset.cle = cle;
  if (!cache.has(cle)) { if (cache.size > 500) cache.clear(); cache.set(cle, invoke('icone', { id, style, teinte })); }
  cache.get(cle).then(u => { if (img.dataset.cle !== cle) return; img.style.visibility = u ? '' : 'hidden'; if (u) img.src = u; });
}
export function verre(parent) {
  const v = el('div', 'verre'); v.setAttribute('aria-hidden', 'true');
  const a = el('div', 'image'), l = el('div', 'loupe'), b = el('div', 'image');
  l.append(b); v.append(a, el('div', 'teinte'), l); parent.prepend(v);
  return {
    image(u, l, h) { for (const e of [a, b]) { e.style.backgroundImage = u ? `url(${u})` : ''; e.style.width = l + 'px'; e.style.height = h + 'px'; } },
    place(x, y) { for (const e of [a, b]) { e.style.left = -x + 'px'; e.style.top = -y + 'px'; } },
  };
}
const T = {
  loupe: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>', micro: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3"/>',
  minuteur: '<circle cx="12" cy="13.5" r="7.5"/><path d="M12 9.5v4l2.5 1.5M9.5 2.5h5"/>', son: '<path d="M4 9.5v5h3.5L12 18V6L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>',
  muet: '<path d="M4 9.5v5h3.5L12 18V6L7.5 9.5zM16 9.5l5 5M21 9.5l-5 5"/>', verrou: '<rect x="5" y="11" width="14" height="9" rx="2.5"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  lune: '<path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5z"/>', reglage: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  dock: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M8 16.5h8"/>', barre: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 16h18"/>', ilot: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9.5 7.5h5"/>',
  quitter: '<path d="M12 3.5v8M6.5 6.8a8 8 0 1 0 11 0"/>', calcul: '<path d="M5 9h14M5 15h14"/>', web: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c5 5.5 5 11.500 0 17M12 3.500c-5 5.500-5 11.500 0 17"/>',
  depart: '<path d="M5 12h13M13 6.500l5.500 5.500-5.500 5.500"/>', capture: '<path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/>',
  wifi0: '<path d="M12 18.500h.01"/><path d="M8.500 14.700a5 5 0 0 1 7 0M5.500 11.400a9.500 9.500 0 0 1 13 0M2.500 8a14 14 0 0 1 19 0" opacity=".28"/>', wifi1: '<path d="M12 18.500h.01M8.500 14.700a5 5 0 0 1 7 0"/><path d="M5.500 11.400a9.500 9.500 0 0 1 13 0M2.500 8a14 14 0 0 1 19 0" opacity=".28"/>', wifi2: '<path d="M12 18.500h.01M8.500 14.700a5 5 0 0 1 7 0M5.500 11.400a9.500 9.500 0 0 1 13 0"/><path d="M2.500 8a14 14 0 0 1 19 0" opacity=".28"/>', wifi3: '<path d="M12 18.500h.01M8.500 14.700a5 5 0 0 1 7 0M5.500 11.400a9.500 9.500 0 0 1 13 0M2.500 8a14 14 0 0 1 19 0"/>',
  cable: '<rect x="4" y="5" width="16" height="11" rx="2.500"/><path d="M9 20h6M12 16v4"/>', bluetooth: '<path d="m7 7.500 10 9-5 4.500V3l5 4.500-10 9"/>', soleil: '<circle cx="12" cy="12" r="4"/><path d="M12 3v1.500M12 19.500V21M3 12h1.500M19.500 12H21M5.600 5.600l1.100 1.100M17.300 17.300l1.100 1.100M5.600 18.400l1.100-1.100M17.300 6.700l1.100-1.100"/>', cloche: '<path d="M6 16.500V11a6 6 0 0 1 12 0v5.500l1.500 1.500h-15zM10 20.500a2.200 2.200 0 0 0 4 0"/>',
  bas: '<path d="m6.500 9.500 5.500 5.500 5.500-5.500"/>', haut: '<path d="m6.500 14.500 5.500-5.500 5.500 5.500"/>',
  maison: '<path d="M4 11.500 12 4.500l8 7M6 10v9.500h12V10M10 19.500v-5h4v5"/>', note: '<path d="M9 17.500V5.500l10-2v12"/><circle cx="6.500" cy="17.500" r="2.500"/><circle cx="16.500" cy="15.500" r="2.500"/>', puce: '<rect x="6.500" y="6.500" width="11" height="11" rx="2.500"/><path d="M10 3v3.500M14 3v3.500M10 17.500V21M14 17.500V21M3 10h3.500M3 14h3.500M17.500 10H21M17.500 14H21"/>', copie: '<rect x="8.500" y="8.500" width="11.500" height="11.500" rx="3"/><path d="M15.500 8.500V7a3 3 0 0 0-3-3H7a3 3 0 0 0-3 3v5.500a3 3 0 0 0 3 3h1.500"/>', crayon: '<path d="m5 19 1-4L16.500 4.500a2.100 2.100 0 0 1 3 3L9 18z"/>',
  lire: '<path d="M8 5.500v13l10.500-6.500z" fill="currentColor"/>', pause: '<path d="M8.500 6v12M15.500 6v12" stroke-width="3.200"/>', suivant: '<path d="M6 6.500v11l8.500-5.500zM18 6.500v11" fill="currentColor"/>', precedent: '<path d="M18 6.500v11L9.500 12zM6 6.500v11" fill="currentColor"/>', croix: '<path d="m7 7 10 10M17 7 7 17"/>',
};
export function trace(nom, t = 20) { const d = document.createElement('div'); d.innerHTML = `<svg width="${t}" height="${t}" viewBox="0 0 24 24" aria-hidden="true">${T[nom]}</svg>`; return d.firstChild; }
