/** Le panneau de l'îlot et ses onglets. Les mesures ne tournent que si on les regarde. */
import { invoke, ecouter, $, el, trace, rouler } from './commun.js';
const ONGLETS = [['accueil', 'Accueil', 'maison'], ['musique', 'Musique', 'note'], ['systeme', 'Système', 'puce'], ['copies', 'Copies', 'copie'], ['minuteur', 'Minuteur', 'minuteur'], ['notes', 'Notes', 'crayon']];
const nav = $('#onglets'), pages = $('#pages'), histo = { cpu: Array(28).fill(0), g: Array(28).fill(0) };
let actuel = 'accueil', ouvert = false, tic = 0, media = {};
for (const [id, nom, ico] of ONGLETS) { const b = el('button'); b.dataset.id = id; b.setAttribute('role', 'tab'); b.setAttribute('aria-label', nom); b.append(trace(ico, 17), el('span', '', nom)); b.onclick = () => aller(id); nav.append(b); }
function aller(id) {
  const rang = i => ONGLETS.findIndex(o => o[0] === i), sens = rang(id) >= rang(actuel) ? 1 : -1; actuel = id;
  for (const b of nav.children) b.setAttribute('aria-selected', b.dataset.id === id);
  for (const s of pages.children) { const la = s.dataset.p === id; if (la && !s.classList.contains('la')) { s.style.transition = 'none'; s.style.setProperty('--d', sens * 22 + 'px'); void s.offsetWidth; s.style.transition = ''; } else if (!la) s.style.setProperty('--d', -sens * 22 + 'px'); s.classList.toggle('la', la); s.inert = !la; }
  suivre(); if (id === 'copies') copies(); if (id === 'notes') notes(); if (ouvert) tour();
}
/** La pastille de l'onglet suit la largeur qui s'anime. */
function suivre() { const b = nav.querySelector('[aria-selected=true]'); if (b?.offsetWidth) { nav.style.setProperty('--x', b.offsetLeft + 'px'); nav.style.setProperty('--w', b.offsetWidth + 'px'); } }
new ResizeObserver(suivre).observe(nav); for (const b of nav.children) new ResizeObserver(suivre).observe(b);
for (const c of document.querySelectorAll('[data-va]')) c.onclick = () => aller(c.dataset.va);

function courbe(id, l) { const p = l.map((y, i) => `${(i / (l.length - 1) * 100).toFixed(1)},${(28 - y * .24).toFixed(1)}`); $(`#c-${id} path`).setAttribute('d', `M${p.join(' L')} L100,40 L0,40Z`); }
const JAUGES = [['cpu', 'Processeur'], ['gpu', 'Carte graphique'], ['ram', 'Mémoire'], ['disque', 'Disque C:']];
for (const [id, nom] of JAUGES) { const c = el('div', 'carte'); c.id = 'j-' + id; c.innerHTML = '<svg class="anneau" width="48" height="48" viewBox="0 0 48 48"><circle cx="24" cy="24" r="20"/><circle cx="24" cy="24" r="20" pathLength="1"/></svg>'; c.prepend(el('small', '', nom), el('b', 'gros'), el('small', 'plus')); $('#jauges').append(c); }
function jauge(id, val, texte, plus) { const c = $('#j-' + id); rouler(c.querySelector('b'), texte); c.querySelector('.plus').textContent = plus; const a = c.querySelector('circle+circle'); a.style.strokeDashoffset = 1 - val / 100; a.style.setProperty('--c', val > 88 ? '#ff6b5e' : val > 70 ? '#ffb454' : '#8fe0b0'); }
const mn = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
async function tour() {
  clearTimeout(tic); if (!ouvert) return;
  if (actuel === 'accueil' || actuel === 'systeme') {
    const m = await invoke('mesures'), g = m.gpu;
    histo.cpu.push(m.cpu); histo.cpu.shift(); histo.g.push(g ? g.charge : m.ram); histo.g.shift();
    rouler($('#a-cpu'), Math.round(m.cpu) + ' %'); $('#a-g-nom').textContent = g ? 'Carte graphique' : 'Mémoire'; rouler($('#a-g'), g ? g.temp + '°' : Math.round(m.ram) + ' %'); courbe('cpu', histo.cpu); courbe('g', histo.g);
    const b = await invoke('batterie'); $('#a-bat').closest('.carte').style.display = b ? '' : 'none'; if (b) { rouler($('#a-bat'), b[0] + ' %'); $('#a-bat-plus').textContent = b[1] ? 'Sur secteur' : 'Sur batterie'; $('#a-bat-an').style.strokeDashoffset = 1 - b[0] / 100; $('#a-bat-an').style.setProperty('--c', b[0] <= 20 && !b[1] ? '#ff6b5e' : '#8fe0b0'); }
    jauge('cpu', m.cpu, Math.round(m.cpu) + ' %', navigator.hardwareConcurrency + ' cœurs');
    $('#j-gpu').style.display = g ? '' : 'none'; if (g) jauge('gpu', g.charge, g.temp + '°', `${g.charge} % · ${g.mem_go.toFixed(1).replace('.', ',')} Go`);
    jauge('ram', m.ram, Math.round(m.ram) + ' %', `${m.ram_go.toFixed(0)} sur ${m.ram_total.toFixed(0)} Go`); jauge('disque', m.disque, Math.round(m.disque) + ' %', `${m.disque_libre.toFixed(0)} Go libres`);
  } else if (actuel === 'musique' && media.titre) {
    const [p, d] = await invoke('media_temps'); document.querySelector('.temps').style.visibility = d > 0 ? '' : 'hidden';
    $('#m-pos').textContent = mn(p); $('#m-dur').textContent = mn(d); $('#m-fil').style.transform = `scaleX(${d ? p / d : 0})`;
  }
  clearTimeout(tic); tic = setTimeout(tour, 1100);
}
export function musique(m) {
  media = m; const la = !!m.titre;
  $('#m-vide').style.display = la ? 'none' : ''; $('#m-plein').style.display = la ? '' : 'none';
  $('#a-poc').style.display = m.pochette ? '' : 'none'; if (m.pochette) $('#a-poc').src = m.pochette;
  $('#a-titre').textContent = la ? m.titre : 'Musique'; $('#a-art').textContent = la ? m.artiste : 'Rien ne joue';
}
async function copies() {
  const [l, pause] = await invoke('copies');
  $('#k-vide').style.display = l.length ? 'none' : ''; $('#k-pause').textContent = pause ? 'Reprendre' : 'Mettre en pause'; $('#k-vider').style.display = l.length ? '' : 'none';
  $('#k-liste').replaceChildren(...l.map(c => { const b = el('button', 'copie', c.image ? '' : c.vue); if (c.image) { const i = el('img'); i.src = c.vue; i.alt = 'Image copiée'; b.append(i); } b.onclick = async () => { if (await invoke('copie', { action: 'reprendre', id: c.id })) { b.classList.add('fait'); setTimeout(() => b.classList.remove('fait'), 700); } }; return b; }));
}
$('#k-liste').addEventListener('wheel', e => { $('#k-liste').scrollLeft += e.deltaY; }, { passive: true });
$('#k-pause').onclick = () => invoke('copie', { action: 'pause', id: null }).then(copies); $('#k-vider').onclick = () => invoke('copie', { action: 'vider', id: null }).then(copies);
async function notes() { const l = await invoke('lire_notes'); $('#n-vide').style.display = l.length ? 'none' : ''; $('#n-ouvrir').style.display = l.length ? '' : 'none'; $('#n-liste').replaceChildren(...l.map(t => el('li', '', t))); }
$('#n-ouvrir').onclick = () => invoke('ouvrir_notes');
export function ouvrirPanneau(x) { if (x === ouvert) return; ouvert = x; if (x) { suivre(); if (actuel === 'copies') copies(); if (actuel === 'notes') notes(); tour(); } else clearTimeout(tic); }
ecouter('copies', () => { if (ouvert && actuel === 'copies') copies(); });
musique({}); aller('accueil');
