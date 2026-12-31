/** Les statuts à droite du dock, et le centre de contrôle qui s'ouvre dessus. */
import { invoke, $, el, trace, rouler, THEMES, apparence, surApparence } from './commun.js';
export const etat = el('button', 'etat'); etat.setAttribute('aria-label', 'Centre de contrôle'); etat.setAttribute('aria-expanded', 'false');
const centre = $('#centre');
let s = {}, regles = {};
const net = el('span'), son = el('span'), pile = el('span', 'pile'), jauge = el('span', 'jauge'), niveau = el('i'), pct = el('span');
jauge.append(niveau); pile.append(jauge, pct); const h = el('span', 'heure'), hh = el('b'), dd = el('small'); h.append(hh, dd);
etat.append(net, son, pile, h);
const dessin = (e, nom, t = 19) => { if (e.dataset.t !== nom) { e.dataset.t = nom; e.replaceChildren(trace(nom, t)); } };

function carreau(nom, icone, titre, faire) {
  const b = el('button', 'carreau'), p = el('span', 'puce'), t = el('span'), g = el('b', '', titre), d = el('small');
  dessin(p, icone, 20); t.append(g, d); b.append(p, t); b.onclick = faire;
  return { b, p, d };
}
const occupe = new Set();
const sortir = nom => { centre.dispatchEvent(new Event('fermer')); invoke('commande', { nom }); };
/** Le bouton change tout de suite, puis Windows confirme. */
const radio = nom => async () => { if (s[nom] === null || occupe.has(nom)) return; occupe.add(nom); s = { ...s, [nom]: !s[nom] }; rendre(); await invoke('commande', { nom }); setTimeout(() => occupe.delete(nom), 2500); };
const wifi = carreau('wifi', 'wifi3', 'Wi-Fi', radio('wifi')), bt = carreau('bluetooth', 'bluetooth', 'Bluetooth', radio('bluetooth'));
const notif = carreau('n', 'cloche', 'Notifications', () => sortir('notifications')), rapides = carreau('r', 'reglage', 'Windows', () => sortir('reglages-rapides'));
notif.d.textContent = 'Et calendrier'; rapides.d.textContent = 'Réglages';
const grille = el('div', 'grille'); grille.append(wifi.b, bt.b, notif.b, rapides.b);
function glisse(nom, icone, titre) {
  const g = el('div', 'glisse'), i = el('i'), r = el('input'); Object.assign(r, { type: 'range', min: 0, max: 100 }); r.setAttribute('aria-label', titre);
  g.append(i, trace(icone, 20), r); let attente = 0, tenu = 0;
  const poser = v => { g.style.setProperty('--v', v / 100); g.classList.toggle('plein', v > 11); };
  r.oninput = () => { tenu = Date.now(); poser(+r.value); if (!attente) attente = setTimeout(() => { attente = 0; invoke('commande', { nom, valeur: +r.value }); }, 50); };
  return { g, mettre: v => { if (Date.now() - tenu > 2500) { r.value = v; poser(v); } } };
}
const lum = glisse('luminosite', 'soleil', 'Luminosité'), vol = glisse('volume', 'son', 'Volume');
const themes = el('div', 'themes');
for (const [id, t] of Object.entries(THEMES)) { const b = el('button'), i = el('i'); i.style.background = t.fond; b.append(i, t.nom); b.dataset.id = id; b.onclick = () => invoke('changer_apparence', { theme: id }); themes.append(b); }
const styles = el('div', 'choix'), S = { tuiles: 'Tuiles', verre: 'Cadre', mono: 'Mono', origine: 'Origine' };
for (const [id, n] of Object.entries(S)) { const b = el('button', '', n); b.dataset.id = id; b.onclick = () => invoke('changer_apparence', { icones: id }); styles.append(b); }
const bureau = el('div', 'choix'), B = { verre: 'Cadre', tuiles: 'Tuiles', windows: 'Windows', masque: 'Masqué' };
for (const [id, n] of Object.entries(B)) { const b = el('button', '', n); b.dataset.id = id; b.onclick = () => invoke('changer_apparence', { bureau: id }); bureau.append(b); }
/** Mon image, ou un paysage qui s'anime quand le PC est branché : un pour le jour, un pour la nuit. */
const fonds = el('div', 'choix deux');
for (const [n, faire] of [['Mon image', { fond: '' }], ['Animé', { fond: 'sahel', fondNuit: 'minuit' }]]) { const b = el('button', '', n); b.onclick = () => { if (b.getAttribute('aria-pressed') !== 'true') invoke('changer_apparence', faire); }; fonds.append(b); }
const paysages = (titre, cle) => { const l = el('div', 'paysages'); l.append(el('span', '', titre)); for (const [id, t] of Object.entries(THEMES)) { const b = el('button'), i = el('i', 'p-' + id); b.title = t.nom; b.setAttribute('aria-label', `${titre} : ${t.nom}`); b.dataset.id = id; b.append(i); b.onclick = () => invoke('changer_apparence', { [cle]: id }); l.append(b); } return l; };
const jour = paysages('Jour', 'fond'), nuit = paysages('Nuit', 'fondNuit');
const regle = (cle, titre, nom) => { const b = el('button', 'regle', titre); b.setAttribute('role', 'switch'); b.append(el('i')); b.onclick = async () => { regles[cle] = !regles[cle]; rendre(); await invoke('commande', { nom }); setTimeout(lire, 500); }; return { b, cle }; };
const R = [regle('barre_windows_masquee', 'Remplacer la barre Windows', 'barre-windows'), regle('demarrage', 'Lancer au démarrage', 'demarrage')];
centre.append(grille, lum.g, vol.g, el('h2', '', 'Thème'), themes, el('h2', '', 'Fond d\'écran'), fonds, jour, nuit, el('h2', '', 'Icônes de la barre'), styles, el('h2', '', 'Icônes du bureau'), bureau, ...R.map(r => r.b));

const temps = m => m >= 60 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}` : `${m} min`;
function rendre() {
  const d = new Date(); rouler(hh, d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })); dd.textContent = d.toLocaleDateString('fr-FR', { weekday: 'short', day: 'numeric', month: 'short' });
  dessin(net, s.cable ? 'cable' : 'wifi' + (s.reseau ? Math.max(1, Math.min(3, (s.barres ?? 4) - 1)) : 0));
  dessin(son, s.muet || !s.volume ? 'muet' : 'son');
  pile.style.display = s.batterie == null ? 'none' : '';
  if (s.batterie != null) { niveau.style.width = s.batterie + '%'; rouler(pct, s.batterie + ' %'); jauge.className = 'jauge' + (s.charge ? ' charge' : s.batterie <= 20 ? ' faible' : ''); }
  etat.dataset.info = [s.reseau || 'Hors ligne', s.batterie != null && (s.charge ? 'Sur secteur' : s.minutes ? `Encore ${temps(s.minutes)}` : '')].filter(Boolean).join(' · ');
  wifi.b.setAttribute('aria-pressed', !!s.wifi); wifi.d.textContent = s.wifi === false ? 'Désactivé' : !s.cable && s.reseau || 'Non connecté';
  bt.b.setAttribute('aria-pressed', !!s.bluetooth); bt.d.textContent = s.bluetooth == null ? 'Indisponible' : s.bluetooth ? 'Activé' : 'Désactivé';
  lum.g.style.display = s.luminosite == null ? 'none' : ''; if (s.luminosite != null) lum.mettre(s.luminosite);
  vol.mettre(s.muet ? 0 : s.volume ?? 0);
  for (const { b, cle } of R) b.setAttribute('aria-checked', !!regles[cle]);
}
surApparence(a => { for (const g of [themes, styles]) for (const b of g.children) b.setAttribute('aria-pressed', b.dataset.id === a.theme || b.dataset.id === a.icones); styles.style.setProperty('--n', Object.keys(S).indexOf(a.icones)); for (const b of bureau.children) b.setAttribute('aria-pressed', b.dataset.id === a.bureau); bureau.style.setProperty('--n', Object.keys(B).indexOf(a.bureau));
  const n = a.fond ? 1 : 0; [...fonds.children].forEach((b, i) => b.setAttribute('aria-pressed', i === n)); fonds.style.setProperty('--n', n);
  for (const [l, id] of [[jour, a.fond], [nuit, a.fond_nuit || a.fond]]) { l.style.display = n ? '' : 'none'; for (const b of l.querySelectorAll('button')) b.setAttribute('aria-pressed', b.dataset.id === id); }
  centre.dispatchEvent(new Event('taille')); });
const lire = async () => { regles = await invoke('etat'); rendre(); };
export function statut(n) { for (const o of occupe) n = { ...n, [o]: s[o] }; s = n; rendre(); }
export function ouvrir(x) { centre.classList.toggle('ouvert', x); centre.inert = !x; etat.setAttribute('aria-expanded', x); if (x) lire(); }
rendre(); setInterval(rendre, 1000);
