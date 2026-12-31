# Sécurité

## Signaler un problème

Écris [un signalement privé](https://github.com/Kevinlk02/brise/security/advisories/new), pas un message public : cela laisse le temps de corriger avant que d'autres n'en profitent. Dis ce que tu as fait, ce qui s'est passé et ta version de Brise.

Seule la dernière version est corrigée.

## Ce qui te protège

| Risque | Ce que fait Brise |
|---|---|
| Une fausse mise à jour | Chaque version est signée. La clé privée n'est pas sur GitHub : un fichier changé sur la page des versions est refusé. Une version plus ancienne aussi |
| Un fichier piégé dans « Téléchargements » | Depuis la 1.1.0, l'installateur ne charge les DLL de Windows que depuis le dossier système |
| Une prise de contrôle du PC | Brise tourne avec tes droits, jamais en administrateur |
| Une page web malveillante | Les fenêtres de Brise n'affichent que ses propres pages. Les sites s'ouvrent dans ton navigateur |
| Le vol de ta clé Claude | Elle est dans le Gestionnaire d'identification de Windows, jamais dans un fichier de Brise |
| Un mot de passe copié | Les copies marquées comme secrètes par un gestionnaire de mots de passe ne sont pas retenues. Les autres restent en mémoire et disparaissent avec Brise ; « Mettre en pause » les arrête |
| Un ordre inventé par Claude | Seules les actions prévues par Brise sont exécutées : ouvrir, chercher, régler le son… Aucune ne supprime de fichier |

## Ce que Brise voit

- **Le clavier** : elle surveille les touches pour reconnaître ses gestes (Ctrl, Maj, Windows). Elle ne garde et n'envoie aucune frappe : [`src/raccourci.rs`](src/raccourci.rs).
- **Le micro** : seulement pendant un geste ou un clic de ta part.
- **L'écran** : une image du fond, derrière la barre, pour l'effet de verre. Elle reste en mémoire.

## Les limites

- Brise n'a pas de certificat payant : Windows ne connaît pas son auteur et le dit à l'installation.
- Un logiciel malveillant déjà installé sur ton PC a les mêmes droits que Brise. Elle ne peut pas t'en protéger.

## Vérifier ton fichier

Compare cette empreinte avec celle écrite dans la page de la version :

```powershell
Get-FileHash .\Brise-Installation.exe
```
