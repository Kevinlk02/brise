"""L'oreille de Brise : micro, detection de parole et Whisper, entierement sur le PC.
Brise ecrit « ouvre », « demande », « dictee » ou « stop » sur l'entree ; les reponses sortent en JSON, une par ligne.
Le micro n'est ouvert que pendant une ecoute (et la fin du maintien de Ctrl), et rien n'est enregistre."""
import collections, ctypes as C, glob, json, os, queue, sys, sysconfig, threading, time

HZ, BLOC = 16000, 1536
REPOS = 180  # secondes sans parler avant de rendre la memoire de la carte graphique
os.environ['HF_HUB_OFFLINE'] = '1'
sys.stdout.reconfigure(encoding='utf-8'); sys.stdin.reconfigure(encoding='utf-8')
verrou = threading.Lock()
def dire(etat, **k):
    with verrou: print(json.dumps({'etat': etat, **k}, ensure_ascii=False), flush=True)

for d in glob.glob(os.path.join(sysconfig.get_paths()['purelib'], 'nvidia', '*', 'bin')):
    os.add_dll_directory(d); os.environ['PATH'] = d + ';' + os.environ['PATH']

# ---------- Le micro (winmm) ----------
class Format(C.Structure):
    _pack_ = 1
    _fields_ = [('tag', C.c_ushort), ('voies', C.c_ushort), ('hz', C.c_uint), ('debit', C.c_uint), ('bloc', C.c_ushort), ('bits', C.c_ushort), ('plus', C.c_ushort)]
class Entete(C.Structure):
    _fields_ = [('data', C.c_void_p), ('taille', C.c_uint), ('lu', C.c_uint), ('user', C.c_void_p), ('drapeaux', C.c_uint), ('boucles', C.c_uint), ('suite', C.c_void_p), ('reserve', C.c_void_p)]
class Micro:
    def __enter__(self):
        self.w, self.h, self.i = C.WinDLL('winmm'), C.c_void_p(), 0
        f = Format(1, 1, HZ, HZ * 2, 2, 16, 0)
        r = self.w.waveInOpen(C.byref(self.h), C.c_uint(0xFFFFFFFF), C.byref(f), None, None, 0)
        if r: raise OSError(f'waveInOpen {r}')
        self.t = [C.create_string_buffer(BLOC * 2) for _ in range(20)]
        self.e = [Entete(C.addressof(t), BLOC * 2) for t in self.t]
        for e in self.e:
            self.w.waveInPrepareHeader(self.h, C.byref(e), C.sizeof(e)); self.w.waveInAddBuffer(self.h, C.byref(e), C.sizeof(e))
        self.w.waveInStart(self.h)
        return self
    def lire(self):
        e, fin = self.e[self.i], time.time() + 3
        while not e.drapeaux & 1:
            if time.time() > fin: raise OSError('micro muet')
            time.sleep(.01)
        b = self.t[self.i].raw[:e.lu].ljust(BLOC * 2, b'\0')
        self.w.waveInAddBuffer(self.h, C.byref(e), C.sizeof(e)); self.i = (self.i + 1) % len(self.e)
        return b
    def __exit__(self, *_):
        self.w.waveInReset(self.h)
        for e in self.e: self.w.waveInUnprepareHeader(self.h, C.byref(e), C.sizeof(e))
        self.w.waveInClose(self.h)

# ---------- Whisper ----------
FANTOMES = ('sous-titr', 'amara.org', "merci d'avoir regard", 'abonnez-vous', 'tipeurs', 'souscripteurs')  # ce que Whisper invente sur du bruit
# Des phrases variées, exprès : avec seulement des « Ouvre… », Whisper entendrait « ouvre » partout.
EXEMPLES = "Zéphyr, ouvre Claude. Quelle heure est-il ? Mets le volume à 40. Minuteur 10 minutes. Cherche une recette sur YouTube. Il fait beau aujourd'hui. Ferme Chrome. Lance Blender."
class Moteur(threading.Thread):
    def __init__(self):
        super().__init__(daemon=True); self.q = queue.Queue(); self.m = None; self.gpu = False; self.actif = False
        self.noms = None  # les applications de l'utilisateur, pour bien écrire leur nom
    def preparer(self):
        if self.actif: return
        t = time.time()
        if self.m is None:
            from faster_whisper import WhisperModel
            raisons = []
            for nom, ou, calcul in (('large-v3-turbo', 'cuda', 'int8_float16'), ('medium', 'cuda', 'int8_float16'), ('small', 'cuda', 'int8_float16'), ('small', 'cpu', 'int8')):
                try:
                    m = WhisperModel(nom, device=ou, compute_type=calcul, local_files_only=True)
                    # Le premier passage est lent : on le fait sur du silence, pas sur ta phrase.
                    list(m.transcribe(np.zeros(HZ, np.float32), language='fr', beam_size=1)[0])
                    self.m, self.gpu = m, ou == 'cuda'; break
                except Exception as e: raisons.append(f'{nom}/{ou} {type(e).__name__}')
            if self.m is None: raise RuntimeError(', '.join(raisons))
            dire('pret', detail=f'{nom}/{ou} en {time.time() - t:.1f} s')
        elif self.gpu: self.m.model.load_model()
        self.actif = True
    def ecrire(self, son, avant=None):
        self.preparer()
        s, _ = self.m.transcribe(son, language='fr', beam_size=5 if self.gpu else 1, condition_on_previous_text=False, without_timestamps=True, initial_prompt=avant)
        t = ' '.join(x.text.strip() for x in s if x.no_speech_prob < .8).strip()
        return '' if any(f in t.lower() for f in FANTOMES) or t.lower().strip(' .!…*[]()') in ('applaudissements', 'musique', 'rires') else t
    def run(self):
        dit = ''
        while True:
            try: quoi, x = self.q.get(timeout=REPOS)
            except queue.Empty:
                if self.actif and self.gpu: self.m.model.unload_model(to_cpu=True); self.actif = False
                continue
            try:
                if quoi == 'preparer': self.preparer()
                elif quoi == 'debut': dit = ''
                elif quoi == 'demande': dire('texte', texte=self.ecrire(x, avant=self.noms))
                elif quoi == 'dictee':
                    # Le début de la dictée aide à comprendre la suite.
                    t = self.ecrire(x, avant=dit[-200:] or None); dit += ' ' + t; dire('texte', texte=t)
                else: dire('fin')
            except Exception as e:
                if quoi != 'preparer': dire('erreur', code='moteur', detail=f'{type(e).__name__} {e}'[:200])

# ---------- Une ecoute ----------
def vivant(b):
    # Apres l'ouverture, le micro envoie d'abord du silence numerique : rien de ce qui est dit n'y est.
    return (np.frombuffer(b, np.int16) == 0).mean() < .5
def patienter(m, ordres):
    """Le micro s'ouvre pendant que Ctrl est tenu, pour ne pas perdre le premier mot. Rend l'ordre recu et le son deja la."""
    tampon, fin = collections.deque(maxlen=16), time.time() + 5
    while time.time() < fin:
        b = m.lire()
        if vivant(b): tampon.append(b)
        try: return ordres.get_nowait(), tampon
        except queue.Empty: pass
    return None, tampon
def ecouter(usage, ordres, m, tampon):
    silence_fin = 1.0 if usage == 'demande' else .8
    avant, voix, restes = collections.deque(maxlen=5), [], np.zeros(512 * 8, np.float32)
    parle = muet = 0.; attente, entendu, niveau = 0., False, 0
    pas = BLOC / HZ
    def envoyer():
        nonlocal voix, parle, muet, entendu
        if parle >= .2: moteur.q.put((usage, np.concatenate(voix))); entendu = True
        voix, parle, muet = [], 0., 0.
    pret, debut = bool(tampon), time.time()
    if pret: dire('ecoute')
    while True:
        try:
            if ordres.get_nowait() == 'stop': break
        except queue.Empty: pass
        b = tampon.popleft() if tampon else m.lire()
        # « Je t'ecoute » ne s'affiche que quand le micro entend vraiment.
        if not pret:
            if not vivant(b) and time.time() - debut < 2: continue
            pret = True; dire('ecoute')
        x = np.frombuffer(b, np.int16); niveau = max(niveau, int(np.abs(x.astype(np.int32)).max()))
        x = x.astype(np.float32) / 32768; restes = np.concatenate([restes[BLOC:], x])
        if float(vad(restes)[-3:].max()) > .5:
            if not voix: voix = list(avant)
            parle += pas; muet = attente = 0.
        else: muet += pas; attente += pas
        if voix: voix.append(x)
        avant.append(x)
        if voix and (muet >= silence_fin or len(voix) * pas > 25):
            envoyer()
            if usage == 'demande' and entendu: break
        if attente > (4 if entendu else 7): break
    envoyer()
    if not entendu and niveau == 0: return dire('erreur', code='micro', detail='aucun son')
    if entendu: dire('reflechit', pret=moteur.actif)
    moteur.q.put(('fin', None))

def principal():
    ordres = queue.Queue()
    def clavier():
        for l in sys.stdin:
            l = l.strip()
            if l.startswith('noms '): moteur.noms = f'Applications : {l[5:]}. {EXEMPLES}'
            else: ordres.put(l)
        os._exit(0)  # Brise s'est arretee
    threading.Thread(target=clavier, daemon=True).start()
    moteur.start()
    # Au demarrage de Windows, on laisse passer les autres avant de charger le modele.
    try: o = ordres.get(timeout=float(os.environ.get('BRISE_ATTENTE', 12)))
    except queue.Empty: o = None
    while True:
        if o in ('ouvre', 'demande', 'dictee'):
            moteur.q.put(('preparer', None)); tampon = collections.deque()
            try:
                with Micro() as m:
                    if o == 'ouvre': o, tampon = patienter(m, ordres)
                    if o in ('demande', 'dictee'): moteur.q.put(('debut', None)); ecouter(o, ordres, m, tampon)
            except OSError as e: dire('erreur', code='micro', detail=str(e))
            except Exception as e: dire('erreur', code='moteur', detail=f'{type(e).__name__} {e}'[:200])
        elif o is None: moteur.q.put(('preparer', None))
        o = ordres.get()

try:
    import numpy as np
    from faster_whisper.vad import get_vad_model
    vad, moteur = get_vad_model(), Moteur()
except Exception as e:
    dire('erreur', code='moteur', detail=f'{type(e).__name__} {e}'[:200]); sys.exit(1)
if __name__ == '__main__': principal()
