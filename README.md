<p align="center"><img src="docs/logo.png" width="110" alt=""></p>
<h1 align="center">Brise</h1>
<p align="center">Une interface légère pour Windows : une barre de recherche, un dock, un îlot,<br>et <b>Zéphyr</b>, un compagnon à qui tu peux parler.</p>
<p align="center"><a href="https://github.com/Kevinlk02/brise/releases/latest/download/Brise-Installation.exe"><b>⬇ Télécharger Brise pour Windows</b></a> (18 Mo)</p>

<p align="center"><img src="docs/apercu.gif" width="800" alt="La barre de recherche ouvre une application et lance un minuteur, puis Zéphyr écoute"></p>

## Installer

**En vidéo (1 min 26) :**

<a href="docs/installer-brise.mp4"><img src="docs/video.jpg" width="560" alt="Regarder la vidéo d'installation"></a>

1. Télécharge [**Brise-Installation.exe**](https://github.com/Kevinlk02/brise/releases/latest/download/Brise-Installation.exe) et ouvre-le.
2. Windows peut afficher un écran bleu « Windows a protégé votre ordinateur ». Brise n'a pas de signature payante, donc Windows ne la connaît pas encore. Si le fichier vient bien de cette page, clique sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Clique sur **Installer**, puis **Lancer Brise**. Aucun mot de passe administrateur n'est demandé.

Il faut Windows 11, en 64 bits. Brise n'a pas été essayée sur Windows 10.

## S'en servir

| Geste | Ce qui se passe |
|---|---|
| **Ctrl + Maj**, puis relâcher | La barre de recherche s'ouvre : applications, fichiers, calculs, `minuteur 10`, `volume 40`… |
| **Ctrl tenu 3 secondes**, sur le bureau | Tu parles à Zéphyr : « ouvre la calculatrice », « rappelle-moi de sortir dans 10 minutes » |
| **Ctrl tenu 3 secondes**, dans un logiciel | Il **écrit** ce que tu dis, sans obéir. Un appui bref sur Ctrl l'arrête |
| **Clic sur les yeux de Zéphyr**, dans l'îlot | Tu lui donnes un ordre, même quand un logiciel est ouvert |
| Souris sur **l'îlot**, en haut | Musique, processeur, copies récentes, minuteur, notes |
| Clic sur **l'heure**, dans le dock | Wi-Fi, son, luminosité, thèmes, icônes du bureau |
| Taper **quitter** dans la barre | Brise se ferme et Windows redevient comme avant |

Brise laisse la barre des tâches de Windows en place. Pour la remplacer : clic sur l'heure, puis « Remplacer la barre Windows ».

**La toute première fois que tu parles à Zéphyr**, le petit panneau de dictée de Windows s'affiche : s'il pose une question, réponds-lui. Dès que la dictée a marché une fois, il disparaît.

## Mettre à jour

Télécharge le nouveau `Brise-Installation.exe` et ouvre-le : pas besoin de désinstaller, tes réglages et tes notes sont gardés.

## Désinstaller

Paramètres de Windows › Applications › Applications installées › **Brise** › Désinstaller. Une case permet d'effacer aussi tes réglages et tes notes.

## Tes données

- Brise n'envoie rien à son auteur : ni compte, ni statistiques, ni publicité.
- **La voix** passe par la dictée de Windows : quand tu parles, le son est traité en ligne par Microsoft. Il faut donc internet.
- **Claude** est facultatif. Si tu ajoutes ta propre clé, les phrases que Brise ne comprend pas seule partent chez Anthropic, avec le nom de tes applications installées.
- Tes copies récentes restent en mémoire et disparaissent quand Brise se ferme. Les réglages, les notes et le journal des pannes restent sur ton PC.

## Un souci ?

| Problème | Solution |
|---|---|
| La barre Windows ne revient pas | Appuie sur Windows + R, colle `"%LOCALAPPDATA%\Programs\Brise\Brise.exe" --restaurer`, puis Entrée |
| La voix ne démarre pas | Clique dans un champ de texte et fais Windows + H. Si cela ne marche pas non plus, vérifie dans Paramètres › Confidentialité et sécurité : « Voix » (reconnaissance vocale en ligne activée) et « Microphone » (accès autorisé) |
| Zéphyr comprend de travers | La dictée suit la langue du clavier de Windows : choisis le français avec Windows + Espace |
| Ton antivirus s'inquiète | Brise écoute les touches Ctrl et Maj pour ses gestes, ce qui peut l'alerter. Le code est ici, tu peux le lire |
| Autre chose | [Décris le problème ici](https://github.com/Kevinlk02/brise/issues/new), avec le fichier `journal.txt` du dossier `%USERPROFILE%\.brise`. Il ne contient jamais tes paroles |

## Pour les curieux

[Fiche technique](FICHE-TECHNIQUE.md) · [Bibliothèques utilisées](LICENCES-TIERS.md)

Brise est gratuite à utiliser et à essayer. © 2026 Kevinlk02, tous droits réservés sur le code.
