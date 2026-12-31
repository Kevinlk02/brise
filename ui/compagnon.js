/** Le compagnon : il écoute, comprend, agit et répond dans l'îlot. */
import { invoke, ecouter, $, animer, simplifier, apparence } from './commun.js';
import { comprendre, recherche, appCitee } from './intentions.js';
export const parole = { humeur: '' };
export const compagnon = { nom: 'Zéphyr', claude: false };
let apps = [], ilot, fin = 0, suite = null, tour = 0;
const mots = $('#mots'), pause = ms => new Promise(r => setTimeout(r, ms));
const charger = async () => { Object.assign(compagnon, await invoke('compagnon')); apps = (await invoke('lister_apps')).map(a => ({ ...a, s: simplifier(a.nom) })); };

function montrer(humeur, texte, attend = false) {
  clearTimeout(fin); suite = null; parole.humeur = humeur; mots.classList.toggle('attend', attend);
  if (mots.textContent !== texte) { mots.textContent = texte; mots.scrollTop = 0; if (!attend) animer(mots, { opacity: [.3, 1], translate: ['0 5px', '0 0'] }, 300); }
  ilot.rendre();
}
function cacher() { clearTimeout(fin); suite = null; parole.humeur = ''; invoke('fin_ecoute'); ilot.rendre(); }
/** La réponse reste le temps de la lire, et tant que la souris est dessus. */
function dire(texte, humeur = 'content', apres = null) {
  montrer(humeur, texte); suite = apres;
  const attendre = ms => { fin = setTimeout(() => ilot.survole() ? attendre(900) : cacher(), ms); };
  attendre(Math.min(12000, 1700 + texte.length * 48));
}
const PHRASES = {
  micro: ['Je n\'ai pas accès au micro. Clique ici pour vérifier.', 'ms-settings:privacy-microphone'],
  'micro-coupe': ['Ton micro est coupé dans Windows, je ne t\'entends pas. Clique ici pour le rallumer.', null, () => setTimeout(rallumer)],
  moteur: ['Mon oreille n\'a pas démarré. Réessaie ; sinon, regarde le journal.'], silence: ['Je n\'ai rien entendu.'],
  'sans-micro': ['Je ne trouve aucun micro sur ce PC. Branche-en un, puis réessaie.'], internet: ['Il me faut internet pour t\'entendre. Vérifie ta connexion.', 'ms-settings:network-status'],
  accord: ['Windows veut ton accord pour la voix. Clique ici, active la reconnaissance vocale en ligne, puis réessaie.', 'ms-settings:privacy-speech'],
  dictee: ['La dictée n\'a pas démarré. Réessaie dans un champ de texte : si Windows affiche un message, suis-le.'],
};
async function rallumer() { await invoke('rallumer_micro') ? dire('C\'est rallumé. Vas-y, réessaie !') : dire('Windows garde le micro coupé. Regarde la touche micro de ton clavier.', 'perdu', () => invoke('ouvrir', { cible: 'ms-settings:sound' })); }
const CLAUDE = { 'cle-refusee': 'Ta clé Claude est refusée. Reconnecte Claude depuis la recherche.', limite: 'Claude est très demandé. Réessaie dans un instant.', reseau: 'Je n\'arrive pas à joindre Claude.', refus: 'Je ne peux pas t\'aider là-dessus.', cle: 'Claude n\'est pas connecté.' };

const SURS = /\.(pdf|docx?|xlsx?|pptx?|odt|ods|odp|txt|md|csv|rtf|jpe?g|png|webp|gif|bmp|svg|heic|mp[34]|m4a|wav|flac|mov|avi|mkv|webm|psd|ai|indd|prproj|aep|drp|blend|skp|pln|pla|dwg|dxf|ifc|3dm|obj|fbx|stl|zip|rar|7z)$/i;
/** Exécute une action et rend la phrase à dire. */
async function agir(a) {
  switch (a.type) {
    case 'app': return await invoke('ouvrir', { cible: a.app }) ? a.dit : 'Je n\'ai pas réussi à l\'ouvrir';
    case 'web': case 'ouvrir': await invoke('ouvrir', { cible: a.url ?? a.cible }); return a.dit;
    case 'fermer': return await invoke('fermer_app', { id: a.app }) ? a.dit : 'Ce n\'est pas ouvert';
    case 'fichiers': await invoke('chercher_dans_barre', { texte: a.q }); return a.dit;
    case 'fichier': { const f = (await invoke('chercher_fichiers', { q: a.q }))[0]; if (!f) return `Je ne trouve pas « ${a.q} »`;
      // Un programme trouvé par ressemblance de nom ne se lance pas tout seul : on montre, tu choisis.
      if (!f.dossier && !SURS.test(f.nom)) { await invoke('chercher_dans_barre', { texte: a.q }); return 'Choisis le bon fichier'; } await invoke('ouvrir', { cible: f.chemin }); return `J'ouvre ${f.nom}`; }
    case 'commande': await invoke('commande', { nom: a.nom, valeur: a.valeur ?? null }); return a.dit;
    case 'media': await invoke('media_action', { action: a.action }); return a.dit;
    case 'minuteur': ilot.minuteur(a.s, a.nom); return a.dit;
    case 'fond': await invoke('changer_apparence', { fond: a.fond ?? (apparence.fond || (a.nuit ? 'sahel' : null)), fondNuit: a.nuit ?? null }); return a.dit;
    case 'theme': await invoke('changer_apparence', { theme: a.theme }); return a.dit;
    case 'note': return await invoke('noter', { texte: a.texte }) ? a.dit : 'Je n\'ai pas pu noter';
    case 'notes': return await invoke('ouvrir_notes') ? a.dit : 'Tu n\'as pas encore de notes';
    case 'nom': compagnon.nom = a.nom; await invoke('renommer', { nom: a.nom }); return a.dit;
    case 'dire': {
      const d = new Date();
      if (a.quoi === 'heure') return `Il est ${d.getHours()} h ${String(d.getMinutes()).padStart(2, '0')}`;
      if (a.quoi === 'date') return `Nous sommes le ${d.toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })}`;
      if (a.quoi === 'batterie') { const s = await invoke('lire_statut'); return s.batterie == null ? 'Cet ordinateur n\'a pas de batterie' : `Batterie à ${s.batterie} %${s.charge ? ', sur secteur' : ''}`; }
      return a.texte;
    }
  }
  return '';
}
async function enchainer(actions) { const dits = []; for (const [i, a] of actions.entries()) { if (i) await pause(350); dits.push(await agir(a)); } return dits.filter(Boolean); }
const phrase = l => l.map((x, i) => i ? x[0].toLowerCase() + x.slice(1) : x).join(', puis ');

/** Les nouvelles versions de Brise : on prévient, et rien ne s'installe sans un clic. */
const VERSION = { reseau: 'Je n\'ai pas pu joindre la page de Brise. Réessaie plus tard.', verification: 'Le fichier reçu n\'est pas le bon : je ne l\'installe pas.', copie: 'Windows a refusé le fichier. Télécharge la nouvelle version depuis la page de Brise.' };
function proposer(v) { dire(`Brise ${v} est prête. Clique ici pour l'installer.`, 'content', () => setTimeout(installer)); clearTimeout(fin); fin = setTimeout(cacher, 20000); }
/** L'annonce attend que l'îlot soit visible et libre. */
function annoncer(v) { if (!ilot.libre()) return void setTimeout(annoncer, 5000, v); proposer(v); }
/** Une seule fois : les fonds animés se proposent, sans rien changer d'office. */
function montrerFonds() { if (!ilot.libre()) return void setTimeout(montrerFonds, 5000); invoke('commande', { nom: 'fonds-vus' }); dire('Nouveau : ton fond d\'écran peut s\'animer. Clique ici pour essayer : Sahel le jour, Minuit la nuit.', 'content', () => invoke('changer_apparence', { fond: 'sahel', fondNuit: 'minuit' })); clearTimeout(fin); fin = setTimeout(cacher, 15000); }
async function installer() { const n = ++tour; montrer('cherche', 'Je télécharge la nouvelle version, puis je reviens…', true); try { await invoke('installer_version'); if (n === tour) { clearTimeout(fin); fin = setTimeout(cacher, 15000); } } catch (e) { dire(VERSION[e] ?? VERSION.reseau, 'perdu'); } }
async function chercherVersion() { montrer('cherche', 'Je regarde…', true); try { const v = await invoke('chercher_version'); v ? proposer(v) : dire('Tu as déjà la dernière version.'); } catch (e) { dire(VERSION[e] ?? VERSION.reseau, 'perdu'); } }

export async function traiter(texte) {
  const n = ++tour;
  if (texte === '§installer') return installer();
  if (texte === '§version') return chercherVersion();
  if (texte === '§claude') return dire(`Claude est connecté. Pose-moi une question !`);
  montrer('cherche', texte);
  const actions = comprendre(texte, { apps });
  if (!actions.length) return cacher();
  if (actions[0].type === 'version') return chercherVersion();
  const libre = actions.find(a => a.type === 'inconnu' || a.type === 'question');
  try {
    if (!libre) return dire(phrase(await enchainer(actions)));
    if (compagnon.claude) {
      const r = await invoke('demander_claude', { texte: libre.texte }); if (n !== tour) return;
      // Claude propose, mais seules les commandes que le compagnon connaît sont exécutées.
      const c = r.commandes.slice(0, 6).flatMap(x => comprendre(x, { apps })).filter(a => a.type !== 'inconnu' && a.type !== 'question');
      const dits = await enchainer(c); return dire(r.reponse || phrase(dits) || 'Voilà');
    }
    const w = recherche(libre.texte);
    // Une phrase mal entendue ne doit pas partir sur internet : on montre ce qu'on a compris.
    const citee = libre.type === 'inconnu' && appCitee(libre.texte, apps);
    if (citee) return dire(`J'ai entendu « ${libre.texte} ». Clique pour ouvrir ${citee.nom}.`, 'perdu', () => agir({ type: 'app', app: citee.id }));
    if (libre.type === 'inconnu') return dire(`J'ai entendu « ${libre.texte} ». Clique pour le chercher sur Google.`, 'perdu', () => agir(w));
    await agir(w); dire(w.dit);
  } catch (e) { if (n === tour) dire(CLAUDE[e] ?? 'Quelque chose a bloqué. Réessaie.', 'perdu'); }
}
export function ecouterCompagnon(i) {
  ilot = i; charger();
  ecouter('compagnon', charger); ecouter('apps', charger); ecouter('demande', traiter);
  ecouter('version', annoncer); invoke('etat').then(e => { if (e.version) annoncer(e.version); if (!e.fonds_vus) setTimeout(montrerFonds, 20000); }); // annoncée avant que l'îlot soit prêt
  ecouter('a-jour', v => dire(`Me voilà à jour : Brise ${v}.`));
  ecouter('voix', ({ etat, texte, dictee }) => {
    if (etat === 'debut') { tour++; montrer('ecoute', 'J\'ouvre le micro…', true); }
    else if (etat === 'windows-debut') { tour++; montrer('ecoute', 'Première fois : si Windows te pose une question, réponds-lui.', true); }
    else if (etat === 'ecoute') { montrer('ecoute', dictee ? 'J\'écris ce que tu dis. Pour un ordre : « ' + compagnon.nom + ', … »' : "Je t'écoute…", true); }
    else if (etat === 'windows') montrer('ecoute', 'Parle, j\'écris… Clique ici pour arrêter.', true);
    else if (etat === 'windows-fin') dire('Je n\'écoute plus.');
    else if (etat === 'fin' && dictee) dire('C\'est écrit');
    else if (etat === 'reflechit') montrer('cherche', texte, true);
    else if (etat === 'fin') traiter(texte);
    else { const [t, page, geste] = PHRASES[texte] ?? [`L'écoute n'a pas marché (${texte}).`], apres = geste ?? (page ? () => invoke('ouvrir', { cible: page }) : null); dire(t, 'perdu', apres); if (apres) { clearTimeout(fin); fin = setTimeout(cacher, 12000); } }
  });
  // Un clic : suivre la proposition, arrêter l'écoute, ou fermer la bulle.
  $('#parole').onclick = () => { if (suite) { suite(); cacher(); } else if (parole.humeur === 'ecoute') invoke('ecouter'); else if (parole.humeur !== 'cherche') cacher(); };
}
