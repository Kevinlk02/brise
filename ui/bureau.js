import { invoke, ecouter, $, el, poserIcone, animer, surApparence, apparence, fondDe, calme } from './commun.js';
import { creerFond } from './fonds.js';
const zone = $('#bureau'), cases = new Map(); let taille = 48, windows = 48, pas = 90, prise = null, premier = true;

/** La position de Windows est celle de son icône, plus grande que notre cadre : on garde le même centre. */
const gauche = c => c.x + (windows - pas) / 2, haut = c => c.y + (windows - taille) / 2;
function placer(c) { c.e.style.transform = `translate(${gauche(c)}px,${haut(c)}px)`; }
function choisir(c) { for (const o of cases.values()) o.e.classList.toggle('choisi', o === c); }
function creer(x) {
  const c = { e: el('div', 'el'), i: el('img'), s: el('span') }; c.i.alt = ''; c.i.dataset.bureau = '';
  c.e.append(c.i, c.s); zone.append(c.e);
  c.e.ondblclick = () => { animer(c.i, { scale: [1, 1.22, 1], opacity: [1, .6, 1] }, 420); invoke('ouvrir', { cible: c.id }); };
  c.e.oncontextmenu = () => { choisir(c); invoke('menu_icone', { id: c.id }); };
  c.e.onpointerdown = e => { choisir(c); if (e.button === 0) { prise = { c, x: e.clientX, y: e.clientY, ox: c.x, oy: c.y, bouge: false }; c.e.setPointerCapture(e.pointerId); } };
  c.e.onpointermove = e => {
    if (!prise || prise.c !== c) return;
    const dx = e.clientX - prise.x, dy = e.clientY - prise.y;
    if (!prise.bouge && Math.hypot(dx, dy) < 6) return;
    // Pendant le déplacement, toute la fenêtre reçoit la souris.
    if (!prise.bouge) { prise.bouge = true; invoke('saisie_bureau', { oui: true }); c.e.classList.add('tenu'); }
    c.x = prise.ox + dx; c.y = prise.oy + dy; placer(c);
  };
  c.e.onpointerup = c.e.onpointercancel = () => {
    if (!prise || prise.c !== c) return; const { bouge } = prise; prise = null; if (!bouge) return;
    invoke('saisie_bureau', { oui: false }); c.e.classList.remove('tenu');
    // Windows range l'icône sur sa grille et nous renvoie sa vraie place.
    const k = devicePixelRatio; invoke('deplacer_icone', { id: c.id, x: Math.round(c.x * k), y: Math.round(c.y * k) });
  };
  return c;
}
ecouter('elements', b => {
  if (prise?.bouge) return;
  const k = devicePixelRatio; windows = b.icone; taille = Math.round(windows * .82); pas = b.pas_x / k;
  const cle = i => i.split('?')[0], vus = new Set(b.elements.map(x => cle(x.id)));
  for (const [i, c] of cases) if (!vus.has(i)) { cases.delete(i); c.e.style.pointerEvents = 'none'; c.e.style.opacity = 0; setTimeout(() => c.e.remove(), 220); }
  b.elements.forEach(x => {
    let c = cases.get(cle(x.id)); const neuf = !c;
    if (neuf) { c = creer(x); cases.set(cle(x.id), c); c.e.style.transition = 'none'; }
    if (c.id !== x.id) { c.id = x.id; poserIcone(c.i, x.id); }
    c.s.textContent = x.nom; c.x = x.x / k; c.y = x.y / k;
    c.e.style.width = pas + 'px'; c.i.style.width = c.i.style.height = taille + 'px'; placer(c);
    if (neuf) { void c.e.offsetHeight; c.e.style.transition = ''; animer(c.i, { opacity: [0, 1], scale: [.8, 1] }, premier ? 420 + (c.x + c.y) * .25 : 420); }
  });
  premier = false;
  invoke('cases_bureau', { cases: [...cases.values()].map(c => ({ x: gauche(c) + 3, y: haut(c), l: pas - 6, h: Math.max(taille, c.e.offsetHeight) })) });
});
// Le fond animé, sous les icônes. Brise dit quand il peut bouger : sur secteur, bureau visible, session ouverte.
let fond = null, peut = false;
const suivre = a => { const id = fondDe(a), neuf = !fond; if (id) fond ??= window.__fond = creerFond($('#fond'), { photo: image => invoke('fond_anime', { image }) }); if (!(fond?.choisir(id) ?? !id) || !id) invoke('fond_anime', { image: null }); if (neuf) fond?.animer(peut); };
surApparence(suivre);
// Le passage du jour à la nuit se fait tout seul, en fondu.
setInterval(() => { if (apparence.fond_nuit) suivre(apparence); }, 60000);
ecouter('anime', x => { peut = x && !calme; fond?.animer(peut); });
document.oncontextmenu = e => e.preventDefault();
ecouter('survol', x => { if (!x && !prise) choisir(null); });
invoke('pret');
