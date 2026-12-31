import { invoke, ecouter, $, el, Ressort, boucle, poserIcone, animer, verre, trace, calme } from './commun.js';
import { etat, statut, ouvrir as ouvrirCentre } from './centre.js';
const centre = $('#centre');
const BASE = 46, GRAND = calme ? 46 : 72, ECART = 6, MARGE = 9, PORTEE = 132;
const dock = $('#dock'), plaque = $('#plaque'), zoneItems = $('#items'), bulle = $('#bulle'), menu = $('#menu');
const v = verre(plaque), vm = verre(menu), vc = verre(centre);
let noms = new Map(), pins = [], fens = [], items = [], fond = { x: 0, y: 0, l: innerWidth, h: 1080 }, souris = null, survole = null, menuDe = null, centreOuvert = false, zoneAvant = '';

/** La liste : le bouton Brise, les épinglées, puis les autres applications ouvertes. */
function composer() {
  const par = new Map(); for (const f of fens) { if (!par.has(f.app)) par.set(f.app, []); par.get(f.app).push(f); }
  const voulu = [{ id: 'brise', nom: 'Rechercher', sys: true }, ...pins.filter(i => noms.has(i)).map(id => ({ id, nom: noms.get(id), pin: true }))];
  const libres = [...par.keys()].filter(i => !pins.includes(i)).map(id => ({ id, nom: par.get(id)[0].nom }));
  // Les applications déjà affichées gardent leur place, les nouvelles arrivent à droite.
  const rang = new Map(items.map((i, n) => [i.id, n])); libres.sort((a, b) => (rang.get(a.id) ?? 1e3) - (rang.get(b.id) ?? 1e3));
  if (libres.length) voulu.push({ id: 'trait', trait: true }, ...libres);
  voulu.push({ id: 'trait2', trait: true }, { id: 'etat', fixe: true });
  const avant = new Map(items.map(i => [i.id, i]));
  items = voulu.map(w => {
    let it = avant.get(w.id); avant.delete(w.id);
    if (!it) {
      it = w.fixe ? { t: { x: 0 }, e: etat } : { t: new Ressort(items.length ? 0 : (w.trait ? 1 : BASE), 420, 34), e: el(w.trait ? 'div' : 'button', w.trait ? 'trait' : 'item') };
      if (w.fixe) etat.onclick = () => { fermerMenu(); basculerCentre(!centreOuvert); };
      else if (!w.trait) {
        const d = el('div', 'in');
        if (w.sys) { const l = el('div', 'logo'); l.append(trace('loupe', 22)); d.append(l); } else { const i = el('img'); i.alt = ''; poserIcone(i, w.id); d.append(i); }
        it.e.append(d); it.e.onclick = () => cliquer(it); it.e.oncontextmenu = () => ouvrirMenu(it);
      }
      zoneItems.append(it.e);
    }
    Object.assign(it, w, { pin: !!w.pin, f: par.get(w.id) ?? [] });
    if (!w.trait && !w.fixe) { it.e.setAttribute('aria-label', it.nom); it.e.classList.toggle('ouverte', it.f.length > 0); it.e.classList.toggle('active', it.f.some(f => f.active)); }
    if (it.f.length && it.saut) { clearInterval(it.saut); it.saut = null; }
    return it;
  });
  for (const it of avant.values()) { clearInterval(it.saut); it.e.style.pointerEvents = 'none'; const a = animer(it.e, { opacity: [1, 0] }, 160); if (a) a.onfinish = () => it.e.remove(); else it.e.remove(); }
  bouger();
}
const largeur = it => it.trait ? 1 : it.fixe ? etat.offsetWidth : BASE;
const bouger = boucle(dt => {
  // La loupe se calcule sur les positions au repos : l'icône visée ne fuit pas sous la souris.
  const repos = items.reduce((s, i) => s + largeur(i) + ECART, -ECART);
  let x = innerWidth / 2 - repos / 2, vit = false;
  for (const it of items) {
    if (it.fixe) { it.t.x = largeur(it); continue; }
    const c = x + largeur(it) / 2, d = souris === null || menuDe || centreOuvert ? PORTEE : Math.min(PORTEE, Math.abs(souris - c));
    it.t.cible = it.trait ? 1 : BASE + (GRAND - BASE) * (Math.cos(d / PORTEE * Math.PI) + 1) / 2;
    vit = it.t.pas(dt) || vit; x += largeur(it) + ECART;
  }
  const total = items.reduce((s, i) => s + i.t.x + ECART, -ECART);
  let g = innerWidth / 2 - total / 2;
  const pg = g - MARGE;
  plaque.style.left = pg + 'px'; plaque.style.width = total + MARGE * 2 + 'px';
  v.place(fond.x + pg, fond.y + innerHeight - 72);
  for (const it of items) {
    const t = it.t.x; it.c = g + t / 2;
    it.e.style.transform = it.trait || it.fixe ? `translateX(${g}px)` : `translateX(${it.c - BASE / 2}px) scale(${t / BASE})`;
    g += t + ECART;
  }
  if (survole && items.includes(survole)) { const b = bulle.offsetWidth; bulle.style.transform = `translate(${Math.max(6, Math.min(innerWidth - b - 6, survole.c - b / 2))}px,${innerHeight - 19 - (survole.fixe ? BASE : survole.t.x) - 40}px)`; }
  zoner(pg, total + MARGE * 2);
  return vit;
});
function zoner(x, l) {
  let y = innerHeight - 72 - (souris !== null ? 26 : 0), z = { x, y, l, h: innerHeight - y };
  const haut = centreOuvert ? centre : menuDe ? menu : null;
  if (haut) { const k = +haut.style.zoom || 1, r = { left: haut.offsetLeft * k, right: (haut.offsetLeft + haut.offsetWidth) * k, top: haut.offsetTop * k }, g = Math.min(x, r.left); z = { x: g, y: r.top - 12, l: Math.max(x + l, r.right) - g, h: innerHeight - r.top + 12 }; }
  z = Object.fromEntries(Object.entries(z).map(([k, n]) => [k, Math.round(n)]));
  const s = JSON.stringify(z); if (s !== zoneAvant) { zoneAvant = s; invoke('zone', { zone: z }); }
}
function montrerBulle(it) {
  if (it === survole) return; survole = it;
  if (it) bulle.textContent = it.fixe ? etat.dataset.info : it.nom;
  bulle.style.opacity = it && !menuDe ? 1 : 0; if (it) bouger();
}
function quitter() { souris = null; montrerBulle(null); fermerMenu(); clearTimeout(depart); depart = setTimeout(() => basculerCentre(false), 700); bouger(); }
let depart = 0;
function caler() {
  // Sur un petit écran, le panneau rétrécit au lieu de dépasser en haut.
  centre.style.zoom = 1; const k = Math.min(1, (Math.min(innerHeight, fond.y + innerHeight) - 98) / centre.offsetHeight); centre.style.zoom = k;
  const l = 336 * k, e = items.find(i => i.fixe), g = Math.max(8, Math.min(innerWidth - l - 8, e.c + e.t.x / 2 + MARGE - l)); centre.style.left = g / k + 'px'; centre.style.bottom = 90 / k + 'px'; const r = centre.getBoundingClientRect(); vc.place(fond.x + g, fond.y + innerHeight - 90 - r.height);
}
centre.addEventListener('taille', () => { if (centreOuvert) { caler(); bouger(); } });
function basculerCentre(x) {
  if (x === centreOuvert) return; centreOuvert = x; montrerBulle(null);
  if (x) caler();
  ouvrirCentre(x); bouger();
}
document.onmousemove = e => {
  clearTimeout(depart);
  if (e.clientY < innerHeight - 120) return;
  souris = e.clientX;
  const p = items.filter(i => !i.trait && i.c !== undefined).find(i => Math.abs(i.c - souris) <= i.t.x / 2 + ECART / 2);
  montrerBulle(menuDe || centreOuvert ? null : p ?? null); bouger();
};
async function cliquer(it) {
  fermerMenu(); basculerCentre(false);
  if (it.sys) return invoke('demander_barre');
  if (!it.f.length) return lancer(it);
  const i = it.f.findIndex(f => f.active);
  // Déjà devant : on réduit, ou on passe à la fenêtre suivante de la même application.
  if (i >= 0 && it.f.length === 1) return invoke('fenetre', { action: 'reduire', hwnd: it.f[0].hwnd });
  invoke('fenetre', { action: 'activer', hwnd: (it.f[i + 1] ?? it.f[0]).hwnd });
}
async function lancer(it) {
  const saut = () => animer(it.e.firstChild, { translate: ['0 0', '0 -20px', '0 0', '0 -6px', '0 0'], easing: ['ease-out', 'ease-in', 'ease-out', 'ease-in', 'linear'] }, 760);
  if (!await invoke('ouvrir', { cible: it.id })) return animer(it.e.firstChild, { translate: ['0 0', '-5px 0', '5px 0', '-3px 0', '0 0'] }, 320);
  saut(); clearInterval(it.saut); let n = 0; if (!it.f.length) it.saut = setInterval(() => { if (++n > 6) { clearInterval(it.saut); it.saut = null; } else saut(); }, 860);
}
function ouvrirMenu(it) {
  if (it.sys) return; basculerCentre(false); menuDe = it; montrerBulle(null);
  menu.querySelectorAll('button,hr').forEach(e => e.remove());
  const b = (t, f) => { const e = el('button', '', t); e.setAttribute('role', 'menuitem'); e.onclick = () => { fermerMenu(); f(); }; menu.append(e); };
  for (const f of it.f.slice(0, 4)) b(f.titre, () => invoke('fenetre', { action: 'activer', hwnd: f.hwnd }));
  if (it.f.length) menu.append(el('hr'));
  b(it.f.length ? 'Nouvelle fenêtre' : 'Ouvrir', () => lancer(it));
  if (noms.has(it.id)) b(it.pin ? 'Retirer du dock' : 'Garder dans le dock', () => { pins = it.pin ? pins.filter(i => i !== it.id) : [...pins, it.id]; invoke('enregistrer_epingles', { ids: pins }); composer(); });
  if (it.f.length) b(it.f.length > 1 ? 'Fermer les fenêtres' : 'Fermer', () => it.f.forEach(f => invoke('fenetre', { action: 'fermer', hwnd: f.hwnd })));
  const l = menu.offsetWidth, x = Math.max(8, Math.min(innerWidth - l - 8, it.c - l / 2));
  menu.style.left = x + 'px'; vm.place(fond.x + x, fond.y + innerHeight - 90 - menu.offsetHeight);
  menu.classList.add('ouvert'); bouger();
}
function fermerMenu() { if (!menuDe) return; menuDe = null; menu.classList.remove('ouvert'); bouger(); }
document.onmousedown = e => { if (menuDe && !menu.contains(e.target)) fermerMenu(); if (centreOuvert && !centre.contains(e.target) && !etat.contains(e.target)) basculerCentre(false); };
document.onkeydown = e => { if (e.key === 'Escape') { fermerMenu(); basculerCentre(false); } };
document.oncontextmenu = e => e.preventDefault();
const lireFond = async () => { fond = await invoke('fond'); v.image(fond.image, fond.l, fond.h); vm.image(fond.image, fond.l, fond.h); vc.image(fond.image, fond.l, fond.h); bouger(); };
const lireApps = async () => { noms = new Map((await invoke('lister_apps')).map(a => [a.id, a.nom])); pins = await invoke('epingles'); composer(); };
onresize = () => bouger();
ecouter('visible', x => { dock.classList.toggle('visible', x); if (!x) { quitter(); basculerCentre(false); } });
centre.addEventListener('fermer', () => basculerCentre(false));
ecouter('statut', x => { if (x) { const l = etat.offsetWidth; statut(x); if (l !== etat.offsetWidth) bouger(); } });
ecouter('survol', x => { if (x) clearTimeout(depart); else quitter(); });
ecouter('fenetres', f => { fens = f; composer(); });
ecouter('fond', lireFond); ecouter('apps', lireApps);
await Promise.all([lireApps(), lireFond()]); invoke('pret');
