# Fiche technique

| | |
|---|---|
| Version | 1.2.1 |
| Système | Windows 11, 64 bits (essayée sur un PC Windows 11) |
| Fichier | `Brise-Installation.exe`, 18 Mo, tout compris |
| Écrit en | Rust et Tauri 2 ; l'interface est en HTML, CSS et JavaScript, sans bibliothèque |
| Affichage | Microsoft Edge WebView2, déjà présent dans Windows 11 |
| Droits | Ceux de l'utilisateur, jamais administrateur |
| Internet | Seulement pour la voix (Microsoft), les nouvelles versions (GitHub, se coupe), Claude (facultatif) et les pages web que tu ouvres |
| Langue | Français |
| Signature | Mises à jour signées par Brise (Ed25519). Pas de certificat payant reconnu par Windows, d'où l'avertissement à l'installation |

## Ce que l'installation change

| Où | Quoi |
|---|---|
| `%LOCALAPPDATA%\Programs\Brise\Brise.exe` | Le programme |
| Menu Démarrer | Le raccourci « Brise » |
| `HKCU\…\Uninstall\Brise` | La ligne dans Paramètres › Applications |
| `HKCU\…\Run`, valeur `Brise` | Seulement si tu coches « Lancer Brise au démarrage ». Cela retire aussi l'attente que Windows impose aux programmes du démarrage (`Explorer\Serialize`, `StartupDelayInMSec`) |
| `%USERPROFILE%\.brise` | `config.json` (réglages), `notes.txt`, `journal.txt` (étapes et codes d'erreur, jamais de paroles) |

La désinstallation retire tout ; les réglages et les notes restent, sauf si tu coches la case.

## Vérifier le fichier téléchargé

L'empreinte SHA-256 est écrite dans la page de chaque version. Dans PowerShell :

```powershell
Get-FileHash .\Brise-Installation.exe
```

## Les mises à jour

Une minute après le lancement, puis une fois par jour, Brise lit `version.json` dans la dernière version publiée sur GitHub (`maj.rs`). Ce petit fichier donne le numéro, la taille et l'empreinte SHA-256 du programme, avec une signature Ed25519. Brise n'accepte l'annonce que si la signature correspond à la clé publique qu'elle contient et si le numéro est plus grand que le sien.

Après le clic, elle télécharge le programme, compare sa taille et son empreinte, puis le lance avec `--maj` : il ferme Brise, prend sa place d'un seul coup et la relance. Si la copie échoue, l'ancienne version reste en place.

Une Brise lancée depuis un autre dossier que celui de l'installateur ouvre seulement la page de téléchargement.

## La voix

Par défaut (`"voix": "windows"` dans `config.json`), Brise lance la dictée de Windows (Windows + H). Elle écrit dans le logiciel, ou dans la barre ; la phrase part à Zéphyr après 1,5 s sans nouveau texte. Le petit panneau de Windows est rendu invisible pendant ce temps, puis remis (`panneau.rs`). Lancé à la main, il s'affiche normalement. Tant que la dictée n'a pas marché une fois sur le PC, ou après un échec, il reste visible : il peut avoir une question à poser. Avant chaque dictée, Brise vérifie le micro (branché, autorisé, pas coupé), internet et l'accord pour la voix en ligne, et note ce qui manque dans le journal.

Avec `"voix": "locale"`, puis Brise relancée, la reconnaissance se fait sur le PC, sans internet, avec Whisper. Il faut Python 3 installé pour l'utilisateur, `pip install faster-whisper`, et un modèle déjà téléchargé : `large-v3-turbo` avec une carte NVIDIA, sinon `medium` ou `small`.

## Les fonds animés

Chaque paysage est un petit programme pour la carte graphique (WebGL, `ui/fonds.js`), pas une vidéo : quelques Ko, net à toutes les tailles. Il est dessiné dans la fenêtre du bureau, sous les icônes, à 30 images par seconde et aux trois quarts de la définition de l'écran.

Brise l'arrête sur batterie, quand une fenêtre couvre l'écran principal, ou quand la session est verrouillée. Mesuré sur un portable avec une RTX 4070, en 1920 × 1080 : environ 5 % de la carte graphique avec Sahel, 0 % à l'arrêt. Un PC sans carte graphique dédiée demandera davantage.

Dans `config.json` : `fond` pour le jour, `fond_nuit` pour la nuit (vide : le même).

## Claude (facultatif)

Taper « Connecter Claude » dans la recherche et coller sa clé API. Elle est gardée dans le Gestionnaire d'identification de Windows. L'usage est facturé sur le compte de la clé.

## Compiler

Il faut [Rust](https://rustup.rs) et les outils C++ de Visual Studio.

```powershell
cargo test
cargo build --release
```

Le résultat est `target\release\brise.exe`. Renommé en `Brise-Installation.exe`, ce même fichier devient l'installateur : c'est son nom qui décide.

Pour essayer une version de développement sans toucher à une Brise déjà installée, la variable `BRISE_ESSAI` désigne un dossier de réglages à part ; le verrou, le registre et la clé Claude sont alors séparés eux aussi.

## Publier une version

Changer le numéro dans `Cargo.toml` et `tauri.conf.json`, puis :

```powershell
powershell -ExecutionPolicy Bypass -File outils\publier.ps1
```

Le script teste, compile et signe. Il laisse dans `publier` les deux fichiers à joindre à la version `vX.Y.Z` sur GitHub : `Brise-Installation.exe` et `version.json`. La clé privée est dans le Gestionnaire d'identification du PC qui publie, jamais dans ce dépôt.

## Où est quoi

| Fichier | Rôle |
|---|---|
| `src/main.rs` | Fenêtres, souris, commandes de l'interface |
| `src/installation.rs` | Installer, mettre à jour, désinstaller |
| `src/maj.rs`, `outils/signer.rs` | Nouvelles versions : vérifier, installer ; signer |
| `src/raccourci.rs` | Gestes du clavier |
| `src/voix.rs`, `panneau.rs`, `oreille.py` | Voix : dictée de Windows, son panneau, Whisper |
| `src/fenetres.rs`, `bureau.rs`, `icones.rs`, `apps.rs` | Fenêtres ouvertes, bureau, icônes, applications |
| `src/systeme.rs`, `statut.rs`, `mesures.rs`, `media.rs` | Son, barre Windows, réseau, processeur, musique |
| `src/copies.rs`, `fichiers.rs`, `config.rs`, `journal.rs` | Copies récentes, recherche de fichiers, réglages, journal |
| `src/claude.rs` | Claude |
| `ui/fonds.js`, `bureau.js` | Fonds animés, icônes du bureau |
| `ui/intentions.js` | Compréhension des phrases |
| `ui/commun.js` | Thèmes et animations |
