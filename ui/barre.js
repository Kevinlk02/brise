import { invoke, ecouter, $, el, simplifier, animer, poserIcone, verre, trace, THEMES, apparence } from './commun.js';
import { calculer, duree } from './calcul.js';
import { note, ALIAS, BRUIT, comprendre } from './intentions.js';
const H = 52, MAX = 7;
const panneau = $('#panneau'), q = $('#q'), liste = $('#liste'), sel = $('#select'), cadre = $('#cadre');
const v = verre(panneau); v.place(50, 40);
$('#loupe').append(trace('loupe', 22)); $('#micro').append(trace('micro', 20));
let apps = [], etat = {}, compagnon = { nom: 'Zéphyr' }, modeCle = false, res = [], choix = 0, tour = 0, ouverte = false, vocal = false, silence = 0;
const lignes = new Map();

const charger = async () => {
  apps = (await invoke('lister_apps')).map(a => ({ ...a, s: simplifier(a.nom) }));
  etat = await invoke('etat'); compagnon = await invoke('compagnon'); favoris = await invoke('favoris'); dessinerAccueil();
  if (ouverte && !vocal && !q.value.trim()) cadre.style.height = '342px';
};
function commandes() {
  const c = (id, nom, mots, icone, fait) => ({ id: 'c:' + id, nom, s: simplifier(nom + ' ' + mots), icone, genre: 'Commande', faire: fait ?? (() => invoke('commande', { nom: id })) });
  const r = (page, nom, mots) => c(page, nom, mots + ' reglages parametres', 'reglage', () => invoke('ouvrir', { cible: 'ms-settings:' + page }));
  return [
    c('muet', 'Couper ou remettre le son', 'muet mute volume', 'muet'), c('verrouiller', "Verrouiller l'ordinateur", 'lock', 'verrou'), c('veille', 'Mettre en veille', 'dormir', 'lune'),
    c('capture', "Capturer l'écran", 'screenshot photo', 'capture', () => invoke('ouvrir', { cible: 'ms-screenclip:' })),
    c('barre-windows', etat.barre_windows_masquee ? 'Remettre la barre Windows' : 'Masquer la barre Windows', 'taches taskbar', 'barre'),
    c('dock', etat.dock ? 'Masquer le dock' : 'Afficher le dock', '', 'dock'), c('ilot', etat.ilot ? "Masquer l'îlot" : "Afficher l'îlot", '', 'ilot'),
    c('demarrage', etat.demarrage ? 'Ne plus lancer Brise au démarrage' : 'Lancer Brise au démarrage', 'windows', 'depart'),
    etat.version ? c('installer-version', `Installer Brise ${etat.version}`, 'mettre a jour mise a jour nouvelle version', 'depart', () => invoke('demande', { texte: '§installer' })) : c('chercher-version', 'Chercher une nouvelle version de Brise', 'mettre a jour mise a jour', 'depart', () => invoke('demande', { texte: '§version' })),
    c('touche-windows', etat.touche_windows ? 'Rendre la touche Windows à Windows' : 'Ouvrir Brise avec la touche Windows', 'clavier raccourci', 'reglage'), c('menu-demarrer', 'Ouvrir le menu Démarrer de Windows', 'eteindre redemarrer arreter', 'barre'),
    c('annonces', etat.annonces ? 'Ne plus annoncer les nouvelles versions' : 'Annoncer les nouvelles versions', 'mise a jour brise', 'cloche'), c('quitter', 'Quitter Brise', 'fermer', 'quitter'),
    ...(compagnon.claude ? [c('oublier-claude', 'Déconnecter Claude', 'cle api ia', 'croix', () => invoke('oublier_claude'))] : [{ ...c('claude', 'Connecter Claude', 'cle api ia intelligence', 'micro'), garde: true, faire: demanderCle }, c('cle-claude', 'Créer une clé Claude', 'api ia console', 'web', () => invoke('ouvrir', { cible: 'https://platform.claude.com/settings/keys' }))]),
    ...Object.entries(THEMES).map(([id, t]) => c('fond-' + id, `Fond animé : ${t.nom}`, 'ecran wallpaper paysage', 'soleil', () => invoke('changer_apparence', { fond: id, fondNuit: '' }))),
    ...(apparence.fond ? [c('fond-mien', 'Reprendre mon image de fond', 'ecran wallpaper anime arreter', 'soleil', () => invoke('changer_apparence', { fond: '' }))] : []),
    r('network-wifi', 'Wi-Fi', 'wifi internet reseau'), r('bluetooth', 'Bluetooth', 'casque'), r('sound', 'Son', 'audio'), r('display', 'Affichage', 'ecran luminosite'), r('personalization-background', "Fond d'écran", 'wallpaper'),
  ];
}
function immediats(brut) {
  const m = simplifier(brut), r = [];
  const t = duree(m);
  if (t) r.push({ id: 'minuteur', nom: `Minuteur de ${t.texte}`, icone: 'minuteur', genre: 'Commande', faire: () => invoke('minuteur', { secondes: t.s }) });
  const vol = m.match(/^(?:volume|son)\s+(\d{1,3})\s*%?$/);
  if (vol && +vol[1] <= 100) r.push({ id: 'volume', nom: `Volume à ${+vol[1]} %`, icone: 'son', genre: 'Commande', faire: () => invoke('commande', { nom: 'volume', valeur: +vol[1] }) });
  const c = calculer(brut);
  if (c) r.push({ id: 'calcul', nom: c, detail: 'Entrée pour copier', icone: 'calcul', genre: 'Calcul', faire: () => copier(c) });
  return r;
}
function copier(t) { const a = el('textarea'); a.value = t.replace(/[\s\u202f\u00a0]/g, ''); a.style.position = 'fixed'; a.style.opacity = 0; document.body.append(a); a.select(); document.execCommand('copy'); a.remove(); }

function chercher() {
  const brut = q.value.trim(), m = simplifier(brut), n = ++tour;
  if (!m) return montrerAccueil();
  panneau.classList.remove('vide');
  const debut = immediats(brut);
  const a = apps.map(x => ({ x, n: Math.max(note(x.s, m), ALIAS[m] && x.s.includes(ALIAS[m]) ? 130 : 0) })).filter(o => o.n).map(o => ({ ...o, n: o.n + Math.min(24, Math.log2(1 + o.x.usages) * 7) - (BRUIT.test(o.x.s) ? 45 : 0) }));
  const c = commandes().map(x => ({ x, n: note(x.s, m) - 6 })).filter(o => o.n > 20);
  const tri = [...a, ...c].sort((p, r) => r.n - p.n).map(({ x }) => x.faire ? x : { id: 'a:' + x.id, nom: x.nom, app: x.id, genre: 'Application', faire: () => invoke('ouvrir', { cible: x.id }) });
  // Une phrase entière : le compagnon la comprend mieux que la recherche.
  const phrase = m.split(/\s+/).length > 1 ? comprendre(brut, { apps }) : [], agit = phrase.length && !phrase.some(a => a.type === 'inconnu' || a.type === 'dire' && a.texte);
  if (phrase.length && !debut.length && (agit || m.split(/\s+/).length > 2)) (agit && !(tri[0] && tri[0].genre !== 'Application' ) && /^(?:ouvr|lanc|cherch|recherch|ferm|rappel|not|met|mont|baiss|coup|quel)/.test(m) ? debut : tri).splice(agit ? 0 : 3, 0, { id: 'demande', nom: agit ? phrase.map(a => a.dit ?? brut).join(', puis ') : `Demander à ${compagnon.nom}`, detail: agit ? '' : brut, icone: 'micro', genre: compagnon.nom, faire: () => invoke('demande', { texte: brut }) });
  const web = { id: 'web', nom: `Chercher « ${brut} » sur Google`, icone: 'web', genre: 'Web', faire: () => invoke('ouvrir', { cible: 'https://www.google.com/search?q=' + encodeURIComponent(brut) }) };
  const composer = f => [...debut, ...tri.slice(0, Math.max(3, MAX - 1 - debut.length - f.length)), ...f].slice(0, MAX - 1).concat(web);
  // Les anciens fichiers restent en place jusqu'aux nouveaux : la liste ne clignote pas.
  afficher(composer(res.filter(r => r.fichier && m.split(/\s+/).every(p => simplifier(r.nom).includes(p)))), true);
  invoke('chercher_fichiers', { q: brut }).then(f => {
    if (n !== tour) return;
    afficher(composer(f.map(x => ({ id: 'f:' + x.chemin, nom: x.nom, detail: x.chemin.split('\\').slice(0, -1).slice(-2).join(' › '), app: x.chemin, fichier: true, genre: x.dossier ? 'Dossier' : 'Fichier', faire: () => invoke('ouvrir', { cible: x.chemin }) }))));
  });
}
const accueil = $('#accueil'), COLONNES = 7;
let favoris = [], cases = [], vise = -1, dessine = '';
/** Les icônes hors de vue ne sont demandées qu'au défilement. */
const veille = new IntersectionObserver(l => { for (const e of l) if (e.isIntersecting) { veille.unobserve(e.target); poserIcone(e.target.querySelector('img'), e.target.dataset.id); } }, { root: accueil, rootMargin: '120px' });
function dessinerAccueil() {
  const par = new Map(apps.map(a => [a.id, a])), f = favoris.map(i => par.get(i)).filter(Boolean).slice(0, 14);
  const tout = apps.filter(a => !BRUIT.test(a.s)).sort((a, b) => a.nom.localeCompare(b.nom, 'fr'));
  const cle = [...f, 0, ...tout].map(a => a.id).join(); if (cle === dessine) return; dessine = cle;
  veille.disconnect(); cases = []; vise = -1;
  accueil.replaceChildren(...[['Favoris', f], ['Toutes les applications', tout]].flatMap(([t, l], g) => {
    const c = el('div', 'cases');
    l.forEach((a, n) => {
      const b = el('div', 'case'), i = el('img'); i.alt = ''; b.dataset.id = a.id; b.setAttribute('role', 'option'); b.append(i, el('span', '', a.nom)); b.title = a.nom;
      const k = cases.push({ b, g, n, id: a.id }) - 1;
      b.onmousemove = e => { if (e.movementX || e.movementY) viser(k, false); }; b.onclick = () => lancerCase(k); c.append(b); veille.observe(b);
    });
    return l.length ? [el('h2', '', t), c] : [];
  }));
}
function viser(k, defiler = true) { cases[vise]?.b.setAttribute('aria-selected', false); vise = k; const c = cases[k]; if (!c) return; c.b.setAttribute('aria-selected', true); if (defiler) c.b.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); }
function lancerCase(k) { if (cases[k]) { invoke('ouvrir', { cible: cases[k].id }); fermer(); } }
function naviguer(t) {
  if (vise < 0) return viser(0);
  if (t === 'ArrowRight') return viser(Math.min(cases.length - 1, vise + 1));
  if (t === 'ArrowLeft') return viser(Math.max(0, vise - 1));
  // Haut et bas gardent la colonne, même en passant d'un groupe à l'autre.
  const c = cases[vise], bas = t === 'ArrowDown', col = c.n % COLONNES, meme = cases.findIndex(x => x.g === c.g && x.n === c.n + (bas ? COLONNES : -COLONNES));
  if (meme >= 0) return viser(meme);
  const autre = cases.filter(x => x.g === c.g + (bas ? 1 : -1)); if (!autre.length) return;
  const rang = bas ? 0 : Math.floor((autre.length - 1) / COLONNES) * COLONNES;
  viser(cases.indexOf(autre[Math.min(autre.length - 1, rang + col)]));
}
function montrerAccueil() { res = []; for (const l of lignes.values()) l.remove(); lignes.clear(); panneau.classList.add('vide'); accueil.scrollTop = 0; viser(-1); cadre.style.height = cases.length ? '342px' : 0; }
function creer(r) {
  const l = el('div', 'ligne'), vis = el('div', 'vis'), noms = el('div', 'noms');
  l.setAttribute('role', 'option'); l.id = 'l' + Math.random().toString(36).slice(2);
  if (r.app) { const i = el('img'); i.alt = ''; poserIcone(i, r.app, r.fichier); vis.append(i); } else { vis.classList.add('rond'); vis.append(trace(r.icone)); }
  noms.append(el('div', 'nom', r.nom)); if (r.detail) noms.append(el('div', 'detail', r.detail));
  l.append(vis, noms, el('span', 'genre', r.genre));
  l.onmousemove = e => { if (e.movementX || e.movementY) choisir(res.findIndex(x => x.id === r.id)); };
  l.onclick = () => { choisir(res.findIndex(x => x.id === r.id)); valider(); };
  return l;
}
function afficher(r) {
  const garde = res[choix]?.id; res = r;
  const ids = new Set(r.map(x => x.id));
  for (const [id, l] of lignes) if (!ids.has(id)) { lignes.delete(id); l.style.opacity = 0; l.style.pointerEvents = 'none'; setTimeout(() => l.remove(), 160); }
  r.forEach((x, i) => {
    let l = lignes.get(x.id); const y = `translateY(${i * H}px)`;
    if (!l) { l = creer(x); l.style.transform = y; lignes.set(x.id, l); liste.append(l); animer(l, { opacity: [0, 1], translate: ['0 6px', '0 0'] }, 240); }
    else { l.style.transform = y; l.querySelector('.nom').textContent = x.nom; }
  });
  cadre.style.height = r.length ? r.length * H + 17 + 'px' : 0;
  q.setAttribute('aria-expanded', r.length > 0);
  // Une sélection déplacée au clavier suit son élément ; sinon, le premier.
  const i = manuel ? r.findIndex(x => x.id === garde) : 0;
  choisir(Math.max(0, i), true);
}
let manuel = false;
function choisir(i, auto = false) {
  if (i < 0) return;
  choix = i; if (!auto) manuel = true;
  sel.style.opacity = res.length ? 1 : 0; sel.style.transform = `translateY(${i * H}px)`;
  res.forEach((r, j) => lignes.get(r.id).setAttribute('aria-selected', j === i));
  q.setAttribute('aria-activedescendant', res[i] ? lignes.get(res[i].id).id : '');
}
function valider() { if (modeCle) return envoyerCle(); const r = res[choix]; if (!r) return; r.faire(); if (!r.garde) fermer(); }
/** La clé se colle dans un champ masqué et part droit au coffre de Windows. */
function demanderCle() { modeCle = true; q.type = 'password'; q.value = ''; q.placeholder = 'Colle ta clé Claude, puis Entrée'; afficher([]); panneau.classList.remove('vide'); q.focus(); }
function finCle() { modeCle = false; q.type = 'text'; q.value = ''; q.placeholder = 'Rechercher ou lancer'; }
async function envoyerCle() {
  const cle = q.value.trim(); if (!cle) return; q.value = ''; q.placeholder = 'Vérification…';
  try { await invoke('connecter_claude', { cle }); finCle(); fermer(); invoke('demande', { texte: '§claude' }); }
  catch (e) { q.placeholder = { 'cle-refusee': 'Cette clé est refusée. Réessaie.', coffre: "Windows n'a pas pu garder la clé." }[e] ?? 'Pas de connexion. Réessaie.'; }
}
/** La dictée de Windows écrit dans le champ ; quand elle se tait, la phrase part au compagnon. */
function dicter() {
  if (vocal) return conclure();
  vocal = true; res = []; for (const l of lignes.values()) l.remove(); lignes.clear();
  panneau.classList.remove('vide'); cadre.style.height = 0; q.value = ''; q.placeholder = 'J\'ouvre le micro…'; q.focus();
  dernier = null; surveiller();
  clearTimeout(silence); silence = setTimeout(conclure, 10000);
}
/** Dit à Brise si le champ a vraiment le curseur : sans lui, la dictée n'écrit nulle part. */
let dernier = null;
function surveiller() { if (!vocal) return; const oui = document.hasFocus() && document.activeElement === q; if (oui !== dernier) invoke('barre_curseur', { oui: dernier = oui }); setTimeout(surveiller, 40); }
function conclure() { if (!vocal) return; const t = q.value.trim(); fermer(); if (t) invoke('demande', { texte: t }); }
function fermer() {
  vocal = false; clearTimeout(silence);
  if (!ouverte) return;
  ouverte = false; tour++; panneau.classList.remove('ouvert'); invoke('humeur', { etat: 'repos' });
  setTimeout(() => { if (!ouverte) invoke("barre_fermee"); }, 150);
}
q.oninput = () => { if (modeCle) return; if (vocal) { if (q.value.trim()) invoke('voix_texte'); clearTimeout(silence); silence = setTimeout(conclure, q.value.trim() ? 1500 : 10000); return; } manuel = false; invoke('humeur', { etat: q.value ? 'cherche' : 'ecoute' }); chercher(); };
document.onkeydown = e => {
  if (e.key === 'Escape') fermer();
  else if (vocal) { if (e.key !== 'Enter') return; conclure(); }
  else if (e.key === 'Enter' && !e.isComposing) { if (modeCle || q.value.trim()) valider(); else lancerCase(vise); }
  else if (modeCle) return;
  else if (!q.value.trim() && e.key.startsWith('Arrow')) naviguer(e.key);
  else if (e.key === 'ArrowDown' && res.length) choisir((choix + 1) % res.length);
  else if (e.key === 'ArrowUp' && res.length) choisir((choix - 1 + res.length) % res.length);
  else return;
  e.preventDefault();
};
document.onmousedown = e => { if (!panneau.contains(e.target)) fermer(); else if (e.target !== q) e.preventDefault(); };
document.oncontextmenu = e => e.preventDefault();
$('#micro').onclick = () => invoke('ecouter');
ecouter('texte', t => { q.value = t; chercher(); }); ecouter('compagnon', () => charger());
ecouter('ouvrir', image => {
  v.image(image, innerWidth, innerHeight);
  finCle(); manuel = false; cadre.style.transition = 'none'; montrerAccueil(); void cadre.offsetHeight; cadre.style.transition = '';
  ouverte = true; q.focus();
  requestAnimationFrame(() => panneau.classList.add('ouvert'));
  invoke('humeur', { etat: 'ecoute' }); charger();
});
ecouter('fermer', fermer);
// Première dictée sur ce PC : le panneau de Windows est visible et peut poser une question.
ecouter('patience', () => { if (!vocal || q.value.trim()) return; q.placeholder = 'Suis le petit panneau de Windows…'; clearTimeout(silence); silence = setTimeout(conclure, 45000); });
ecouter('curseur', () => { if (vocal) { q.blur(); q.focus(); } });
ecouter('absente', () => { if (!vocal || q.value.trim()) return; fermer(); invoke('voix_absente'); }); ecouter('vocal', dicter); ecouter('micro-pret', () => { if (!vocal) return; q.placeholder = 'Parle, je t\'écoute…'; if (!q.value.trim()) { clearTimeout(silence); silence = setTimeout(conclure, 10000); } }); ecouter('apps', charger); charger();
