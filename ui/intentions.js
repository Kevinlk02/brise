/** Comprend une phrase et la change en actions. Tout se passe sur le PC. */
import { calculer, duree } from './calcul.js';

/** Sans accents ni majuscules, à longueur égale : les positions restent celles de la phrase d'origine. */
export const plat = s => [...s.normalize('NFC')].map(c => c === '’' ? "'" : c === '-' || c === '_' ? ' ' : c.length > 1 ? c : (c.normalize('NFD')[0].toLowerCase()[0] ?? c)).join('');

export const ALIAS = { ps: 'photoshop', pr: 'premiere pro', ae: 'after effects', vs: 'visual studio', c4d: 'cinema 4d', navigateur: 'google chrome', chrome: 'google chrome', explorateur: 'explorateur de fichiers', 'mes fichiers': 'explorateur de fichiers', 'bloc note': 'bloc notes', reglages: 'parametres' };
export const BRUIT = /\b(uninstall|desinstaller|aide|help|manual|documentation|website|release notes|faqs?|module docs|sample|tools for)\b/;
const SITES = { youtube: 'https://www.youtube.com', gmail: 'https://mail.google.com', google: 'https://www.google.com', facebook: 'https://www.facebook.com', instagram: 'https://www.instagram.com', whatsapp: 'https://web.whatsapp.com', twitter: 'https://x.com', x: 'https://x.com', tiktok: 'https://www.tiktok.com', netflix: 'https://www.netflix.com', github: 'https://github.com', pinterest: 'https://www.pinterest.com', linkedin: 'https://www.linkedin.com', claude: 'https://claude.ai', chatgpt: 'https://chatgpt.com', maps: 'https://maps.google.com', 'google maps': 'https://maps.google.com', drive: 'https://drive.google.com', 'google drive': 'https://drive.google.com', wikipedia: 'https://fr.wikipedia.org' };
const MOTEURS = { google: ['Google', 'https://www.google.com/search?q='], youtube: ['YouTube', 'https://www.youtube.com/results?search_query='], maps: ['Google Maps', 'https://www.google.com/maps/search/'], images: ['Google Images', 'https://www.google.com/search?tbm=isch&q='], wikipedia: ['Wikipédia', 'https://fr.wikipedia.org/w/index.php?search='] };
export const recherche = (q, m = 'google') => ({ type: 'web', url: MOTEURS[m][1] + encodeURIComponent(q), dit: `Je cherche « ${q} » sur ${MOTEURS[m][0]}` });

/** Pertinence d'un nom : 0 = aucun rapport. */
export function note(s, m) {
  if (s === m) return 120;
  if (s.startsWith(m)) return 100 - s.length / 8;
  const mots = s.split(/\s+/);
  if (m.split(/\s+/).every(p => mots.some(x => x.startsWith(p)))) return 80 - s.length / 8;
  if (m.length > 1 && mots.map(x => x[0]).join('').startsWith(m)) return 62;
  if (m.length > 2 && s.includes(m)) return 48 - s.length / 8;
  if (m.length > 2 && s[0] === m[0]) { let i = 0; for (const c of s) if (c === m[i]) i++; if (i === m.length && s.length < 26) return 22; }
  return 0;
}
/** La dictée colle ou coupe parfois les noms (« da vinci », « archi cad ») : on compare aussi sans espaces. */
function trouverApp(nom, apps, seuil = 60) {
  let m = nom.replace(/^(?:l'application|application|le logiciel|logiciel|le programme|l'appli|appli|le jeu|le|la|les|mon|ma|mes|l')\s*/, '').trim();
  m = ALIAS[m] ?? m; if (!m) return null;
  const c = m.replace(/\s/g, ''); let mieux = null, n = seuil;
  for (const a of apps) {
    if (BRUIT.test(a.s)) continue;
    const s = a.s.replace(/\s/g, '');
    const p = Math.max(note(a.s, m), c.length > 3 ? (s === c ? 118 : s.startsWith(c) ? 92 - s.length / 8 : s.includes(c) ? 74 - s.length / 8 : 0) : 0) + Math.min(6, Math.log2(1 + (a.usages ?? 0)));
    if (p > n) { n = p; mieux = a; }
  }
  return mieux;
}

/** Une phrase réduite à ses sons, à peu près : « Claude », « clode » et « klôd » se ressemblent. */
const sons = s => s.replace(/[^a-z]/g, '').replace(/eau|au/g, 'o').replace(/ph/g, 'f').replace(/ch(?=[rl])|ck|qu|q|c(?![eiyh])/g, 'k').replace(/c(?=[eiy])/g, 's').replace(/ou/g, 'u').replace(/y/g, 'i').replace(/(.)\1+/g, '$1').replace(/h/g, '').replace(/e?[sxt]?$/, '').replace(/e$/, '');
function ecart(a, b) {
  let l = [...Array(b.length + 1).keys()];
  for (let i = 1; i <= a.length; i++) { const n = [i]; for (let j = 1; j <= b.length; j++) n[j] = Math.min(l[j] + 1, n[j - 1] + 1, l[j - 1] + (a[i - 1] !== b[j - 1])); l = n; }
  return l[b.length];
}
/** Pour un nom mal entendu : la seule application qui sonne pareil, sinon rien. */
function appQuiSonne(nom, apps) {
  const m = sons(nom.replace(/^(?:l'application|application|le logiciel|logiciel|l'appli|le|la|les|l')\s*/, '')); if (m.length < 3) return null;
  const r = apps.filter(a => !BRUIT.test(a.s)).map(a => { const s = sons(a.s.replace(/\b(?:adobe|microsoft|google)\b|[\d.]+/g, '')); return { a, d: s.length < 3 ? 9 : ecart(m, s), max: s.length > 6 ? 2 : 1 }; }).filter(x => x.d <= x.max).sort((x, y) => x.d - y.d);
  return r.length && (r.length === 1 || r[0].d < r[1].d) ? r[0].a : null;
}

/** L'application nommée en fin de phrase, quand le reste n'est pas compris (« fondre-moi Claude »). */
export function appCitee(phrase, apps) {
  const l = plat(phrase).replace(/[^a-z\d ]/g, ' ').replace(/\b(?:s il te plait|stp|merci)\s*$/, '').trim().split(/\s+/);
  for (const n of [3, 2, 1]) { if (l.length < n) continue; const q = l.slice(-n).join(' '); if (q.length > 3) { const a = trouverApp(q, apps, n > 1 ? 110 : 97); if (a) return a; } }
  return null;
}

const UN = { zero: 0, un: 1, une: 1, deux: 2, trois: 3, quatre: 4, cinq: 5, six: 6, sept: 7, huit: 8, neuf: 9, dix: 10, onze: 11, douze: 12, treize: 13, quatorze: 14, quinze: 15, seize: 16 };
const DIZ = { vingt: 20, trente: 30, quarante: 40, cinquante: 50, soixante: 60 };
/** « vingt cinq minutes » → « 25 minutes ». */
export function nombres(t) {
  t = t.replace(/quatre vingts?/g, 'octante').replace(/une demi(?:e)? heure|demi heure/g, '30 minutes').replace(/heures? et demie?/g, 'h 30').replace(/un quart d'heure/g, '15 minutes').replace(/\bcent\b/g, '100');
  const D = { ...DIZ, octante: 80 };
  return t.replace(new RegExp(`\\b(${Object.keys(D).join('|')})(?: et)?(?: (${Object.keys(UN).join('|')}))?(?: (sept|huit|neuf))?\\b`, 'g'), (_, d, u, v) => D[d] + (u ? UN[u] : 0) + (v ? UN[v] : 0))
    .replace(new RegExp(`\\bdix (sept|huit|neuf)\\b`, 'g'), (_, u) => 10 + UN[u]).replace(new RegExp(`\\b(${Object.keys(UN).join('|')})\\b`, 'g'), u => UN[u]);
}
const VERBES = "ouvr|lanc|demarr|cherch|recherch|trouv|ferm|met|mont|baiss|augment|diminu|coup|activ|desactiv|rappel|not|regl|pass|verrouill|captur|va |joue|arret";
const POLI = /^(?:(?:ok|hey|dis|alors|bon|donc|euh|salut|bonjour|s'il te plait|stp|[zsd]?e(?:ph|f)[iy]re?s?|est ce que|tu peux|tu pourrais|peux tu|pourrais tu|je veux que tu|je voudrais que tu|je veux|je voudrais|j'aimerais|il faut que tu|il faut|vas y|(?:(?:il|ils|elle|on|tu|vous) )?(?:n'|n |t'|y'?)? ?(?:y )?(?:as?|avez|na) qu'a|(?:il|elle) (?:peut|doit|pourrait)|tu (?:dois|vas)|je t'ai (?:dit|demande) de|essaie de|essaye de)(?:\s*,\s*|\s+))+/;

/** Rend la liste des actions. `ctx` : apps [{id, nom, s, usages}]. Type « inconnu » ou « question » : à Claude, ou au web. */
export function comprendre(phrase, ctx) {
  let brut = phrase.normalize('NFC').trim().replace(/[.!?…\s]+$/, '');
  // « Zéphyr, ouvre… » : la virgule de la dictée ne coupe pas la phrase en deux.
  const appel = POLI.exec(plat(brut)); if (appel) brut = brut.slice(appel[0].length);
  // Un prénom mal entendu (« V4, ouvre Claude ») : un mot seul, une virgule, puis un ordre.
  const mot = new RegExp(`^\\S+\\s*,\\s*(?=(?:m'|me )?(?:${VERBES}))`).exec(plat(brut)); if (mot) brut = brut.slice(mot[0].length);
  if (!brut) return [];
  const p = plat(brut), coupes = [...p.matchAll(new RegExp(`(?:,? (?:et )?(?:puis|ensuite|apres) |,? et |, )(?=(?:${VERBES}))`, 'g'))];
  const morceaux = []; let i = 0; for (const c of coupes) { morceaux.push(brut.slice(i, c.index)); i = c.index + c[0].length; } morceaux.push(brut.slice(i));
  const r = morceaux.map(m => une(m.trim(), ctx));
  // Si un bout de phrase n'est pas compris, la phrase entière a plus de sens que ses morceaux.
  return r.length > 1 && r.some(a => a.type === 'inconnu' || a.type === 'question') ? [une(brut, ctx, true)] : r;
}
function une(brut, { apps }, entier = false) {
  const poli = POLI.exec(plat(brut)); if (poli) brut = brut.slice(poli[0].length);
  // « … qu'à m'ouvrir Claude » : le « m' » ne change pas l'ordre.
  const pour = new RegExp(`^(?:m'|me |nous )(?=${VERBES})`).exec(plat(brut)); if (pour) brut = brut.slice(pour[0].length);
  const fin = /(?:,? s'il te plait|,? stp|,? merci)$/.exec(plat(brut)); if (fin) brut = brut.slice(0, fin.index);
  const t = plat(brut), n = nombres(t); let m;
  /** Le groupe k, dans l'orthographe d'origine. */
  const dit = k => m.indices[k] ? brut.slice(...m.indices[k]).trim() : '';
  const inconnu = { type: 'inconnu', texte: brut };
  if (entier) return /^(?:qui|que|quoi|quel|pourquoi|comment|combien)/.test(t) ? { type: 'question', texte: brut } : inconnu;

  // Rappels et minuteurs
  if (m = /^rappelle(?:r)?(?: moi)?(?: de| d'| que je dois| qu'il faut)?\s*(.*?)\s*dans (.+)$/d.exec(t)) { const d = duree('minuteur ' + nombres(m[2]).replace(/\ben tout\b/, '').trim()); if (d) { const q = dit(1); return { type: 'minuteur', s: d.s, nom: q, dit: q ? `Je te rappelle « ${q} » dans ${d.texte}` : `Je te préviens dans ${d.texte}` }; } }
  if (m = /^rappelle(?:r)?(?: moi)?\s*dans (.+?) (?:de |d'|que )(.+)$/d.exec(t)) { const d = duree('minuteur ' + nombres(m[1])); if (d) return { type: 'minuteur', s: d.s, nom: dit(2), dit: `Je te rappelle « ${dit(2)} » dans ${d.texte}` }; }
  if (m = /^(?:(?:met(?:s|tre)?|lancer?|demarrer?|regler?|fai(?:s|re))(?: moi)? )?(?:un |1 |le )?(?:minuteur|timer|chrono(?:metre)?|compte a rebours)(?: (?:de|pour|a))?\s*(.*)$/.exec(n)) { const d = duree('minuteur ' + m[1]); if (d) return { type: 'minuteur', s: d.s, nom: '', dit: `C'est parti pour ${d.texte}` }; }
  if (/^(?:arreter?|stopper?|annuler?|couper?)(?: le)? (?:minuteur|timer|chrono|rappel)/.test(t)) return { type: 'minuteur', s: 0, dit: 'Minuteur arrêté' };

  // Son, écran, connexions
  if (m = /(?:volume|son)(?: a| sur)? (\d{1,3})/.exec(n)) { if (+m[1] <= 100) return { type: 'commande', nom: 'volume', valeur: +m[1], dit: `Volume à ${+m[1]} %` }; }
  if (/^(?:monter?|augmenter?|mets? plus fort|plus fort)(?:.*(?:son|volume))?$/.test(t)) return { type: 'commande', nom: 'volume-delta', valeur: 12, dit: 'Je monte le son' };
  if (/^(?:baisser?|diminuer?|moins fort)(?:.*(?:son|volume))?$/.test(t)) return { type: 'commande', nom: 'volume-delta', valeur: -12, dit: 'Je baisse le son' };
  if (/^(?:couper?|remettre|remets?|activer?|desactiver?)(?: le)? son$/.test(t)) return { type: 'commande', nom: 'silence', valeur: /^(?:coup|desactiv)/.test(t) ? 1 : 0, dit: /^(?:coup|desactiv)/.test(t) ? 'Son coupé' : 'Son remis' };
  if (m = /luminosite(?: a| sur)? (\d{1,3})/.exec(n)) return { type: 'commande', nom: 'luminosite', valeur: Math.min(100, +m[1]), dit: `Luminosité à ${Math.min(100, +m[1])} %` };
  if (m = /^(activer?|allumer?|desactiver?|couper?|eteindre|eteins)(?: le)? (wi ?fi|bluetooth)$/.exec(t)) { const oui = /^(?:activ|allum)/.test(m[1]), b = m[2] === 'bluetooth'; return { type: 'commande', nom: b ? 'radio-bluetooth' : 'radio-wifi', valeur: oui ? 1 : 0, dit: `${b ? 'Bluetooth' : 'Wi-Fi'} ${oui ? 'activé' : 'désactivé'}` }; }

  // Musique
  if (/^(?:mets? (?:la musique |le son )?(?:en )?pause|pause|arreter? la musique|stop(?:per)? la musique|mets? la musique|remets? la musique|reprend(?:s|re)? la musique|joue(?:r)? la musique|lecture)$/.test(t)) return { type: 'media', action: 'lecture', dit: /pause|arret|stop/.test(t) ? 'Pause' : 'Musique' };
  if (/^(?:(?:passer?|mets?)(?: a)?(?: la| au)? )?(?:chanson|musique|morceau|titre|piste)? ?suivante?$/.test(t)) return { type: 'media', action: 'suivant', dit: 'Suivante' };
  if (/^(?:(?:remets?|mets?)(?: la)? )?(?:chanson|musique|morceau|titre|piste)? ?precedente?$/.test(t)) return { type: 'media', action: 'precedent', dit: 'Précédente' };

  // L'ordinateur
  if (/^(?:ouvr|affich|montr)\w*(?: moi)? (?:le )?menu (?:demarrer|windows)$/.test(t)) return { type: 'commande', nom: 'menu-demarrer', dit: 'Voici le menu Démarrer' };
  if (/^(?:mets?[ -]toi|mettre|mets?)(?: brise)? a jour(?: brise)?$|^(?:cherche\w* )?(?:une |la )?(?:nouvelle version|mise a jour)(?: de brise)?$/.test(t)) return { type: 'version' };
  if (/^verrouille/.test(t)) return { type: 'commande', nom: 'verrouiller', dit: 'Je verrouille' };
  if (/^(?:mets?|passer?)?(?: (?:le pc|l'ordinateur|l'ordi|toi))?(?: en)? ?veille$/.test(t)) return { type: 'commande', nom: 'veille', dit: 'Bonne nuit' };
  if (/capture(?:r|s)?(?: d'ecran| l'ecran)?$/.test(t)) return { type: 'ouvrir', cible: 'ms-screenclip:', dit: "Choisis la zone à capturer" };
  if (m = /\bfonds?(?: d'ecran)?(?: animes?)? (brise|clair|minuit|sahel|lagune)(?: (?:pour |dans )?(?:le |la )?(jour|journee|nuit|soir))?$/.exec(t)) { const nom = m[1][0].toUpperCase() + m[1].slice(1), q = m[2]; return { type: 'fond', ...(!q ? { fond: m[1], nuit: '' } : /^j/.test(q) ? { fond: m[1] } : { nuit: m[1] }), dit: `Fond ${nom}${!q ? '' : /^j/.test(q) ? ' le jour' : ' la nuit'}` }; }
  if (/^(?:enlev\w*|retir\w*|arret\w*|coup\w*|desactiv\w*|supprim\w*)(?: moi)? (?:le |les )?fonds?(?: d'ecran)? animes?$|^(?:remet\w*|repren\w*) mon (?:fond|image)(?: d'ecran| de fond)?$/.test(t)) return { type: 'fond', fond: '', dit: 'Je remets ton image' };
  if (/^(?:met\w*|activ\w*|lanc\w*|affich\w*)?(?: moi)? ?(?:le |un |les |des )?fonds?(?: d'ecran)? animes?$/.test(t)) return { type: 'fond', fond: 'sahel', nuit: 'minuit', dit: 'Sahel le jour, Minuit la nuit' };
  if (m = /theme (brise|clair|minuit|sahel|lagune)$/.exec(t)) return { type: 'theme', theme: m[1], dit: `Thème ${m[1][0].toUpperCase() + m[1].slice(1)}` };
  if (m = /^(?:note|noter|prends? en note|prends? note)(?: que| de| :)?\s+(.+)$/d.exec(t)) return { type: 'note', texte: dit(1), dit: "C'est noté" };
  if (/^(?:ouvr\w*|montr\w*|affich\w*|lis)(?: moi)? (?:mes|les) notes$/.test(t)) return { type: 'notes', dit: 'Voici tes notes' };
  if (m = /^(?:appelle toi|tu t'appelles|je t'appelle(?:rai)?|ton nom (?:est|sera))\s+([\wà-ÿ' -]{2,20})$/di.exec(t)) { const nom = dit(1); return { type: 'nom', nom: nom[0].toUpperCase() + nom.slice(1), dit: `Enchanté, moi c'est ${nom[0].toUpperCase() + nom.slice(1)}` }; }
  if (/quelle heure|l'heure (?:est il|qu'il est)/.test(t)) return { type: 'dire', quoi: 'heure' };
  if (/quel jour|quelle (?:est la )?date|on est le combien/.test(t)) return { type: 'dire', quoi: 'date' };
  if (/batterie/.test(t) && t.length < 45) return { type: 'dire', quoi: 'batterie' };

  // Chercher
  if (m = /^(?:re)?cherch\w*(?: moi)?(?: (?:le|un|mon|la|les|mes))? (?:fichiers?|dossiers?|documents?)\s+(.+)$/d.exec(t) ?? /^(?:re)?trouv\w*(?: moi)? (?:(?:le|un|mon|la|les|mes) )?(?:fichiers?|dossiers?|documents?)\s+(.+)$/d.exec(t)) return { type: 'fichiers', q: dit(1), dit: `Je cherche « ${dit(1)} » dans tes fichiers` };
  if (m = /^(?:(?:faire|fais|lancer?) une )?(?:re)?cherch\w*(?: moi)?(?: sur (google maps|google images|google|youtube|chrome|internet|le web|wikipedia|maps))?\s+(?:sur |des informations sur |pour )?(.+?)(?: (?:sur|dans) (google maps|google images|google|youtube|chrome|internet|le web|wikipedia|maps))?$/d.exec(t)) {
    const ou = (m[1] ?? m[3] ?? 'google'), k = /maps/.test(ou) ? 'maps' : /images/.test(ou) ? 'images' : MOTEURS[ou] ? ou : 'google'; return recherche(dit(2), k);
  }
  if (m = /^(?:mets?|joue|lancer?|regarder?)(?: moi)? (.+?) sur youtube$/d.exec(t)) return recherche(dit(1), 'youtube');

  // Fermer
  if (m = /^(?:fermer?|quitter?)\s+(.+)$/d.exec(t)) { const a = trouverApp(m[1], apps); if (a) return { type: 'fermer', app: a.id, dit: `Je ferme ${a.nom}` }; return inconnu; }

  // Ouvrir
  if (m = /^(?:ouvr\w*|lanc\w*|demarr\w*|allum\w*|va(?:s)? sur|aller sur|met(?:s)?|affich\w*|montr\w*)(?: moi)?\s+(.+)$/d.exec(t)) {
    const x = m[1], f = /^(?:(?:le|un|mon|la|les|mes) )?(?:fichiers?|dossiers?|documents?) (.+)$/d.exec(x);
    if (f) { m = { indices: [0, [m.indices[1][0] + f.indices[1][0], m.indices[1][0] + f.indices[1][1]]] }; return { type: 'fichier', q: dit(1), dit: `J'ouvre « ${dit(1)} »` }; }
    const a = trouverApp(x, apps); if (a) return { type: 'app', app: a.id, dit: `J'ouvre ${a.nom}` };
    const s = x.replace(/^(?:le site(?: de)?|la page|le|la|l')\s*/, ''); if (SITES[s]) return { type: 'web', url: SITES[s], dit: `J'ouvre ${s[0].toUpperCase() + s.slice(1)}` };
    const p = appQuiSonne(x, apps); if (p) return { type: 'app', app: p.id, dit: `J'ouvre ${p.nom}` };
    if (/^[\w-]+(?:\.[\w-]+)*\.(?:com|fr|org|net|dev|io|ne|tg|app)$/.test(s)) return { type: 'web', url: 'https://' + s, dit: `J'ouvre ${s}` };
    return inconnu;
  }

  const calc = calculer(n.replace(/^(?:combien (?:font|fait)|calcule(?:r)?|ca fait combien)\s*/, '').replace(/ fois | multiplie par /g, '*').replace(/ plus /g, '+').replace(/ moins /g, '-').replace(/ divise par | sur /g, '/').replace(/ pour cent| pourcent/g, '%'));
  if (calc) return { type: 'dire', texte: `Ça fait ${calc}` };
  const seul = trouverApp(t, apps, 90); if (seul) return { type: 'app', app: seul.id, dit: `J'ouvre ${seul.nom}` };
  // « Je t'ai dit d'ouvrir Claude » : l'ordre est au milieu de la phrase.
  if ((m = /^(.*?)\b(?:ouvrir|ouvre|lancer|lance|demarrer|demarre)(?: moi)?\s+(.+)$/.exec(t)) && m[1] && !/\b(?:pas|jamais|pourquoi|comment|quand|qui)\b|\b(?:n'|ne )$/.test(m[1])) { const a = trouverApp(m[2], apps, 74) ?? appQuiSonne(m[2], apps); if (a) return { type: 'app', app: a.id, dit: `J'ouvre ${a.nom}` }; }
  if (/^(?:qui|que|quoi|qu'|quel|pourquoi|comment|combien|ou |quand|est ce|c'est quoi|expliqu|racont|ecri|tradui|resum|donne|aide)/.test(t)) return { type: 'question', texte: brut };
  return inconnu;
}
