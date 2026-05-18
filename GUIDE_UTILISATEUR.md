# Guide d'utilisation — Copro-Comptes

**Copro-Comptes** est un outil en ligne de commande qui vous permet de produire les états financiers annuels de votre syndicat de copropriété à partir de vos relevés bancaires Desjardins.

---

## Prérequis

### Télécharger vos relevés OFX

Avant de lancer l'outil, vous devez télécharger **tous vos relevés mensuels** depuis AccèsD Affaires au format OFX :

1. Connectez-vous à **AccèsD Affaires** (Desjardins)
2. Pour chaque compte (opérations, fond de prévoyance, fond d'auto-assurance) :
   - Allez dans l'historique des transactions
   - Sélectionnez chaque mois de l'exercice financier
   - Exportez au format **OFX** (aussi appelé « Microsoft Money »)
3. Placez **tous** les fichiers `.ofx` dans **un seul dossier** sur votre ordinateur

> Les fichiers peuvent s'appeler `releve.ofx`, `releve (1).ofx`, etc. — l'outil les détecte automatiquement.

---

## Lancer l'outil

### Windows

Double-cliquez sur `copro-comptes.exe`, ou ouvrez un terminal **Windows Terminal** et tapez :

```
copro-comptes.exe
```

> ⚠️ Utilisez **Windows Terminal** ou **PowerShell** — l'ancien `cmd.exe` peut ne pas afficher les couleurs correctement.

### Linux / macOS

```bash
./copro-comptes
```

---

## Étapes de l'assistant

### Étape 1 — Sélection du dossier

L'outil vous demande l'emplacement de vos fichiers OFX.

- Appuyez sur **F** ou **Entrée** (si le champ est vide) pour ouvrir l'explorateur de fichiers natif
- Ou tapez directement le chemin du dossier, puis appuyez sur **Entrée**

### Étape 2 — Identification des comptes

L'outil détecte automatiquement tous les comptes présents dans vos fichiers OFX. Vous devez indiquer le rôle de chacun :

| Rôle | Description |
|---|---|
| **Compte opérations** | Le compte courant du syndicat (dépenses courantes, frais de condo) |
| **Fond de prévoyance** | Le compte d'épargne pour les travaux majeurs |
| **Fond d'auto-assurance** | Le compte d'épargne pour la franchise d'assurance |
| **Ignorer ce compte** | Compte à ne pas inclure dans le rapport |

Utilisez les touches **↑ ↓** pour naviguer entre les comptes et **← →** pour changer le rôle. Appuyez sur **Entrée** pour confirmer.

### Étape 3 — Catégorisation des transactions

Pour chaque transaction, vous devez choisir une catégorie en appuyant sur la touche indiquée :

| Touche | Catégorie |
|---|---|
| **1** | Frais de condo (cotisations des copropriétaires) |
| **2** | Assurances |
| **3** | Frais syndicat horizontal |
| **4** | Intérêts / Revenus de placement |
| **5** | Travaux et entretien |
| **6** | Transfert → Fond de prévoyance |
| **7** | Transfert → Fond d'auto-assurance |
| **8** | Transfert → Compte opération |
| **9** | Utilisation fond d'auto-assurance |
| **0** | Frais bancaires |
| **F** | Frais administratifs |
| **A** | Remboursement dépense d'un membre |
| **R** | Autre revenu |
| **I** | Ignorer cette transaction |

> 💡 **Suggestion automatique :** L'outil mémorise vos choix. À la prochaine utilisation, il suggère automatiquement la catégorie pour les transactions similaires. Appuyez sur **Entrée** pour confirmer la suggestion.

**Pour les frais de condo**, l'outil vous demandera :
- Le nombre de logements dans l'immeuble
- Si le paiement est **groupé** (un seul virement pour tous les logements) ou **unitaire** (un paiement par logement)

### Étape 4 — Soldes d'ouverture

L'outil calcule automatiquement les soldes au début de l'exercice à partir de vos relevés. Vérifiez et corrigez si nécessaire :

- **Fond de prévoyance** — solde au 1er jour de l'exercice
- **Fond d'auto-assurance** — solde au 1er jour de l'exercice
- **Compte d'opération** — solde au 1er jour de l'exercice (entrez 0 si inconnu)

### Étape 5 — Prévisionnel (facultatif)

L'outil peut produire un **budget prévisionnel** pour l'année suivante. Si vous choisissez **O** :

1. **Taux d'inflation** — ex : `3.5` pour 3,5 %
2. **Nouveaux frais de condo** par logement par mois (0 = conserver le même montant)
3. **Cible du fond de prévoyance** (0 si pas d'objectif précis)
4. **Dépenses exceptionnelles planifiées** — décrivez chaque dépense et son montant estimé, puis laissez vide et appuyez sur **Entrée** pour terminer

---

## Le rapport Excel

Le fichier Excel est généré dans le **même dossier que vos fichiers OFX**. Il contient les feuilles suivantes :

| Feuille | Contenu |
|---|---|
| **Titre** | Page couverture avec le nom du syndicat et la date |
| **État des résultats** | Revenus, charges et excédent/déficit de l'exercice |
| **Fond de prévoyance** | Mouvements du fond (cotisations, intérêts, dépenses, solde final) |
| **Fond d'auto-assurance** | Mouvements du fond d'auto-assurance |
| **Transactions** | Détail complet de toutes les transactions catégorisées |
| **Prévisionnel** | Budget estimatif de l'année suivante (si demandé) |

---

## Raccourcis clavier

| Touche | Action |
|---|---|
| **Entrée** | Confirmer / Avancer |
| **Échap** | Retour à l'étape précédente |
| **Ctrl+Q** | Quitter l'outil |
| **F** | Ouvrir l'explorateur de fichiers (étape 1) |

---

## Questions fréquentes

**L'outil ne trouve pas mes fichiers OFX.**
Assurez-vous que tous les fichiers se terminent par `.ofx` ou `.qfx` et qu'ils sont tous dans le même dossier.

**Un compte apparaît plusieurs fois.**
C'est normal si vous avez téléchargé plusieurs relevés mensuels pour le même compte. L'outil les regroupe automatiquement.

**La suggestion de catégorie est mauvaise.**
Ignorez-la en appuyant sur la touche de la bonne catégorie. L'outil apprendra votre correction pour les prochaines fois.

**Le fichier Excel est introuvable.**
Il est créé dans le dossier contenant vos fichiers OFX, sous le nom `rapport-AAAA.xlsx`.

**Les couleurs ne s'affichent pas correctement sous Windows.**
Utilisez **Windows Terminal** (disponible gratuitement dans le Microsoft Store) plutôt que l'invite de commandes classique.
