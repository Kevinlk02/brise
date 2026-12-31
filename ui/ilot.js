import { invoke, ecouter, $, Ressort, boucle, rouler, trace, animer } from './commun.js';
import { ouvrirPanneau, musique } from './onglets.js';
import { ecouterCompagnon, parole, compagnon } from './compagnon.js';
const corps = $('#ilot'), petit = $('#petit'), grand = $('#grand'), vueParole = $('#parole'), ruban = $('#ruban');
const L = new Ressort(118, 300, 26), H = new Ressort(32, 300, 27);
for (const [id, i] of Object.entries({ precedent: 'precedent', suivant: 'suivant', stop: 'croix' })) $('#' + id).append(trace(i, 18));
let media = {}, fin = 0, duree = 0, motif = '', sonVu = null, sonFin = 0, sonne = null, large = false, deplie = false, repli = 0, humeur = 'repos', dictee = '', prepareFin = 0, zoneAvant = '';

const bouger = boucle(dt => {
  const a = L.pas(dt), b = H.pas(dt);
  corps.style.width = L.x + 'px'; corps.style.height = H.x + 'px'; corps.style.borderRadius = Math.min(H.x / 2, 28) + 'px';
  return a || b;
});
const horloge = () => new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
const compte = s => { const h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), c = String(s % 60).padStart(2, '0'); return h ? `${h}:${String(m).padStart(2, '0')}:${c}` : `${m}:${c}`; };

function rendre() {
  const reste = fin ? Math.max(0, Math.ceil((fin - Date.now()) / 1000)) : 0;
  if (fin && !reste && !sonne) finir();
  const joue = media.joue && media.titre;
  corps.classList.toggle('compte', !!fin);
  $('#mini').style.display = !fin && joue && media.pochette ? '' : 'none';
  $('#ondes').style.display = !fin && joue ? '' : 'none';
  petit.querySelector('.tete').style.display = !dictee && !fin && joue && media.pochette && !['ecoute', 'cherche'].includes(humeur) ? 'none' : '';
  corps.classList.toggle('volume', sonVu !== null);
  if (!fin && joue && !dictee && sonVu === null) { delete $('#info').dataset.v; $('#info').textContent = media.titre; } else rouler($('#info'), sonVu !== null ? sonVu : dictee ? `Garde Ctrl · ${Math.max(1, Math.ceil((prepareFin - Date.now()) / 1000))}` : sonne ? motif || "C'est l'heure" : fin ? compte(reste) : horloge());
  rouler($('#heure'), horloge());
  $('#date').textContent = new Date().toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' });
  rouler($('#r-heure'), horloge()); $('#r-date').textContent = $('#date').textContent;
  $('#r-media').style.display = media.titre && !fin ? '' : 'none'; $('#r-temps').style.display = fin ? '' : 'none'; if (fin) rouler($('#r-temps'), sonne ? 'Terminé' : compte(reste));
  for (const b of document.querySelectorAll('.lui')) b.title = `Parler à ${compagnon.nom}`;
  $('#rt').style.display = fin ? '' : 'none'; $('#choix-temps').style.display = fin ? 'none' : '';
  if (fin) { rouler($('#reste'), sonne ? 'Terminé' : compte(reste)); $('#motif').textContent = (motif || 'Minuteur'); $('#anneau circle+circle').style.strokeDashoffset = 1 - reste / duree; }
  corps.classList.toggle('prepare', dictee === 'prepare');
  corps.classList.toggle('parle', !!parole.humeur);
  corps.dataset.humeur = parole.humeur ? parole.humeur : dictee ? 'ecoute' : sonne ? 'fini' : humeur !== 'repos' ? humeur : joue && !fin ? 'musique' : 'repos';
  corps.classList.toggle('large', large && deplie); ouvrirPanneau(large && deplie); corps.classList.toggle('moyen', large && !deplie && !parole.humeur);
  const vue = parole.humeur ? vueParole : large ? (deplie ? grand : ruban) : null;
  L.cible = vue ? vue.offsetWidth : Math.ceil(petit.offsetWidth); H.cible = vue ? vue.offsetHeight : 32;
  bouger();
  // La zone vise la taille finale, avec le bord haut de l'écran compris.
  const z = { x: Math.round(innerWidth / 2 - L.cible / 2 - 4), y: 0, l: Math.round(L.cible + 8), h: H.cible + 13 }, s = JSON.stringify(z);
  if (s !== zoneAvant) { zoneAvant = s; invoke('zone', { zone: z }); }
}
function finir() {
  let n = 0; invoke('ilot_priorite', { niveau: 2 });
  const coup = () => { invoke('sonner'); animer(corps, { scale: [1, 1.09, 1] }, 420); if (++n >= 12) arreter(); };
  sonne = setInterval(coup, 1600); coup();
}
function arreter() { clearInterval(sonne); sonne = null; fin = 0; motif = ''; invoke('ilot_priorite', { niveau: 0 }); rendre(); }
$('#stop').onclick = arreter;
$('#plus').onclick = () => { if (sonne) { clearInterval(sonne); sonne = null; fin = Date.now(); duree = 0; invoke('ilot_priorite', { niveau: 1 }); } fin += 60000; duree += 60; rendre(); };
petit.onclick = () => { if (sonne) arreter(); };
for (const b of document.querySelectorAll('.lui')) b.onclick = e => { e.stopPropagation(); invoke('ecouter'); };
petit.querySelector('.tete').onclick = e => { if (!sonne) { e.stopPropagation(); invoke('ecouter'); } };
const derouler = x => { deplie = x; $('#derouler').setAttribute('aria-expanded', x); rendre(); };
$('#derouler').append(trace('bas', 18)); $('#replier').append(trace('haut', 18)); $('#derouler').onclick = () => derouler(true); $('#replier').onclick = () => derouler(false);
$('#r-lecture').onclick = () => invoke('media_action', { action: 'lecture' });
function lancerMinuteur(s, nom = '') { if (!s) return arreter(); clearInterval(sonne); sonne = null; motif = nom; duree = s; fin = Date.now() + s * 1000; invoke('ilot_priorite', { niveau: 1 }); rendre(); }
ecouterCompagnon({ rendre: () => rendre(), minuteur: lancerMinuteur, survole: () => large, libre: () => corps.classList.contains('visible') && !parole.humeur && !dictee && !sonne });
for (const a of ['precedent', 'suivant', 'lecture']) $('#' + a).onclick = () => invoke('media_action', { action: a });
document.oncontextmenu = e => e.preventDefault();

// Les yeux suivent la souris et clignent de temps en temps.
document.onmousemove = e => { const r = corps.getBoundingClientRect(); corps.style.setProperty('--rx', Math.max(-3, Math.min(3, (e.clientX - r.left - r.width / 2) / 40)) + 'px'); corps.style.setProperty('--ry', Math.max(-2, Math.min(2, (e.clientY - 20) / 30)) + 'px'); };
(function cligner() { setTimeout(() => { if (humeur === 'repos') { corps.classList.add('cligne'); setTimeout(() => corps.classList.remove('cligne'), 110); } cligner(); }, 2600 + Math.random() * 4200); })();

ecouter('visible', x => { corps.classList.toggle('visible', x); if (!x) { large = deplie = false; rendre(); } });
ecouter('volume', ([v, muet]) => {
  corps.style.setProperty('--v', muet ? 0 : v / 100); sonVu = muet ? 'Muet' : `${v} %`; clearTimeout(sonFin);
  sonFin = setTimeout(() => { sonVu = null; rendre(); }, 1500); rendre();
});
// Molette sur la pastille : le volume.
petit.addEventListener('wheel', e => invoke('commande', { nom: 'volume-delta', valeur: e.deltaY < 0 ? 4 : -4 }), { passive: true });
ecouter('survol', x => {
  clearTimeout(repli);
  const poser = () => { large = x; if (!x) { deplie = false; corps.style.setProperty('--rx', 0); corps.style.setProperty('--ry', 0); } rendre(); };
  // Déroulé, le panneau pardonne une petite sortie de la souris.
  if (x || !deplie) poser(); else repli = setTimeout(poser, 450);
});
ecouter('humeur', h => { humeur = h; rendre(); });
ecouter('dictee', d => {
  dictee = d === 'non' ? '' : d; prepareFin = Date.now() + 2400;
  if (dictee) animer(corps, { scale: [1, 1.06, 1] }, 420);
  rendre();
});
ecouter('minuteur', s => lancerMinuteur(s));
ecouter('media', m => {
  const nouveau = m.titre !== media.titre; media = m;
  $('#titre').textContent = m.titre; $('#artiste').textContent = m.artiste; for (const [b, t] of [['#lecture', 20], ['#r-lecture', 16]]) $(b).replaceChildren(trace(m.joue ? 'pause' : 'lire', t)); $('#r-titre').textContent = m.titre; $('#r-poc').style.display = m.pochette ? '' : 'none';
  for (const i of [$('#mini'), $('#pochette'), $('#r-poc')]) { if (m.pochette) i.src = m.pochette; }
  $('#pochette').style.display = m.pochette ? '' : 'none';
  if (nouveau && m.titre) animer($('#m-plein'), { opacity: [0, 1], translate: ['0 6px', '0 0'] });
  musique(m);
  rendre();
});
for (const m of [1, 5, 10, 25]) { const b = document.createElement('button'); b.className = 'carte'; const n = document.createElement('b'), t = document.createElement('small'); n.className = 'gros'; n.textContent = m; t.textContent = m > 1 ? 'minutes' : 'minute'; b.append(n, t); b.onclick = () => lancerMinuteur(m * 60); $('#choix-temps').append(b); }
// Quatre fois par seconde pour un minuteur, une fois sinon.
(function battre() { rendre(); setTimeout(battre, fin || dictee ? 250 : 1000 - Date.now() % 1000); })(); rendre(); invoke('pret');
