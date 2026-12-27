# V-COMP

**V-COMP** est une application de bureau Windows permettant de compresser des vidéos en choisissant une taille cible en mégaoctets (Mo). Le projet est développé en **Rust**, avec une interface graphique construite avec **egui/eframe** et un moteur de compression fourni par **FFmpeg**.

L'interface reprend une direction artistique sombre, ivoire et dorée, inspirée de l'ambiance visuelle de *NieR:Automata*. Il s'agit d'une inspiration graphique : V-COMP n'est pas un produit officiel lié à NieR ou à ses ayants droit.

> **À propos du développement — vibe coding**  
> V-COMP a été réalisé dans une démarche de *vibe coding*, avec l'aide de ChatGPT. ChatGPT a servi d'assistant pour apprendre Rust, expliquer les notions utilisées, proposer des structures de code, générer des premières versions et aider au débogage. Le projet a ensuite été adapté, exécuté et testé dans l'environnement Windows du développeur. L'utilisation d'une IA ne remplace pas la compréhension, les vérifications et les tests nécessaires avant de distribuer le logiciel.

---

## Fonctionnalités

- Sélection de plusieurs vidéos depuis une boîte de dialogue Windows.
- Ajout de vidéos par glisser-déposer dans la fenêtre.
- File d'attente : les vidéos sont compressées **l'une après l'autre**, dans l'ordre d'ajout.
- Choix de la taille cible en Mo, avec **9 Mo comme valeur par défaut**.
- Affichage du poids original, du poids obtenu après compression et du pourcentage de réduction.
- Progression individuelle de chaque vidéo et progression globale de la file.
- Affichage de l'étape de traitement : première passe ou deuxième passe FFmpeg.
- Estimation du temps restant pendant le traitement.
- Bouton **AFFICHER** pour ouvrir dans l'Explorateur Windows le dossier contenant le résultat.
- Interface redimensionnable avec défilement pour les petites fenêtres.
- Icône intégrée à l'application Windows et icône de fenêtre chargée depuis le fichier PNG.
- Version portable Windows x64 préparée avec un script PowerShell.

### Formats d'entrée

L'interface accepte les extensions suivantes : `.mp4`, `.mkv`, `.avi`, `.mov`, `.webm` et `.m4v`.

Le résultat est généré au format **MP4**. Il est enregistré dans le même dossier que la vidéo source, avec le suffixe `_compressee.mp4`.

---

## Technologies utilisées

### 1. Rust

[Rust](https://www.rust-lang.org/) est le langage principal du projet. Il sert à développer la logique de l'application : gestion de la file d'attente, validation des paramètres, manipulation des chemins et fichiers, lancement des programmes externes et communication entre les différentes parties du logiciel.

Quelques éléments de la bibliothèque standard Rust utilisés dans le projet :

| Module / type | Rôle dans V-COMP |
|---|---|
| `std::fs` | Lire les métadonnées des fichiers, récupérer leur taille et vérifier les résultats. |
| `std::path::{Path, PathBuf}` | Manipuler les chemins des vidéos et des fichiers de sortie. |
| `std::process::Command` | Lancer FFmpeg, FFprobe et l'Explorateur Windows. |
| `std::process::Stdio` | Rediriger la sortie standard de FFmpeg afin de lire sa progression. |
| `std::io::{BufRead, BufReader}` | Lire progressivement les messages envoyés par FFmpeg. |
| `std::thread` | Exécuter la file de compression dans un thread séparé de l'interface. |
| `std::sync::mpsc` | Transmettre les messages de progression et de fin entre le thread de travail et l'interface. |
| `std::time::{Instant, Duration}` | Mesurer le temps écoulé et actualiser l'interface pendant le traitement. |

### 2. egui et eframe

[egui](https://www.egui.rs/) est la bibliothèque utilisée pour construire l'interface graphique. [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) fournit le cadre d'exécution de cette interface sous forme d'application de bureau native.

Ils permettent notamment de créer :

- les fenêtres, boutons, champs de saisie et zones de défilement ;
- la file d'attente et les cartes représentant les vidéos ;
- les barres de progression ;
- le thème sombre avec les couleurs ivoire et dorées ;
- la fenêtre redimensionnable et son icône.

L'interface utilise le modèle *immediate mode* d'egui : les éléments visuels sont redessinés à partir de l'état actuel de l'application à chaque actualisation.

### 3. rfd

[rfd](https://github.com/PolyMeilex/rfd) fournit les boîtes de dialogue natives de sélection de fichiers. V-COMP l'utilise pour permettre de choisir plusieurs vidéos depuis l'Explorateur Windows.

Le glisser-déposer est, quant à lui, récupéré à partir des événements de fichiers déposés transmis à egui/eframe.

### 4. FFmpeg et FFprobe

[FFmpeg](https://ffmpeg.org/) est le moteur externe qui effectue réellement la compression vidéo. Rust prépare les paramètres et lance FFmpeg ; l'encodage est effectué par FFmpeg, et non par un encodeur vidéo écrit directement en Rust.

[FFprobe](https://ffmpeg.org/ffprobe.html), fourni avec FFmpeg, est utilisé pour lire la durée de la vidéo. Rust récupère aussi la taille du fichier original avec `std::fs::metadata`.

V-COMP utilise notamment les composants et paramètres suivants :

| Technologie / paramètre | Utilisation |
|---|---|
| `libx264` | Encodeur vidéo H.264 utilisé par FFmpeg. |
| Encodage en deux passes | Une première passe analyse la vidéo ; la deuxième produit le fichier compressé en utilisant les informations collectées. |
| `-b:v` | Définit le débit vidéo calculé à partir de la taille cible et de la durée. |
| `-preset veryfast` | Privilégie une vitesse d'encodage rapide, avec un compromis sur l'efficacité de compression. |
| `-passlogfile` | Définit le préfixe des fichiers temporaires de statistiques des deux passes. |
| `aac` à `128k` | Encode la piste audio en AAC avec un débit demandé de 128 kbit/s. |
| `-movflags +faststart` | Place les informations nécessaires au démarrage de lecture MP4 au début du fichier. |
| `-progress pipe:1` | Demande à FFmpeg d'envoyer des informations structurées de progression dans la sortie standard. |

#### Comment la taille cible est-elle estimée ?

Le programme réserve une marge de 5 % sur la taille demandée, puis réserve environ 128 kbit/s pour l'audio. Le débit vidéo est ensuite estimé à partir du nombre de bits disponible et de la durée de la vidéo.

Il s'agit d'une **estimation**, pas d'une garantie de taille exacte. La taille réelle peut légèrement varier selon le contenu de la vidéo, les pistes audio et les caractéristiques de l'encodage.

### 5. Threads et communication entre l'interface et FFmpeg

La compression peut durer plusieurs secondes ou minutes. Pour éviter de bloquer la fenêtre, V-COMP exécute la file dans un thread séparé avec `std::thread`.

Le thread de travail envoie des messages à l'interface par un canal `std::sync::mpsc`. Ces messages indiquent notamment :

- le démarrage du traitement d'une vidéo ;
- le pourcentage d'avancement et l'étape actuelle ;
- la réussite ou l'échec de la compression ;
- la fin de la file d'attente.

La progression d'une vidéo est répartie en deux parties : environ 0 à 50 % pour la première passe, puis 50 à 100 % pour la deuxième passe. La progression est calculée à partir du temps de média traité signalé par FFmpeg et de la durée connue par FFprobe. Elle reste donc indicative.

### 6. Icônes et création de l'exécutable Windows

- `assets/vcomp.png` est chargé au démarrage pour définir l'icône de la fenêtre.
- `assets/vcomp.ico` est intégré aux ressources de l'exécutable Windows.
- `build.rs` est un script de compilation Rust exécuté par Cargo.
- [`winres`](https://crates.io/crates/winres) permet d'ajouter l'icône et certaines informations de version/identification aux ressources Windows de l'exécutable.
- Le script `prepare-vcomp-windows.ps1` automatise la compilation Release et la préparation du dossier portable.

---

## Architecture simplifiée

```text
Utilisateur
    |
    v
Interface graphique (egui / eframe)
    |
    +--> Sélection des vidéos (rfd) ou glisser-déposer
    |
    v
File d'attente Rust
    |
    v
Thread de compression (std::thread)
    |
    +--> FFprobe : lecture de la durée
    |
    +--> Calcul du débit en fonction de la taille cible
    |
    +--> FFmpeg / libx264 : première passe
    |
    +--> FFmpeg / libx264 + AAC : deuxième passe
    |
    v
Fichier MP4 compressé dans le dossier source
    |
    v
Messages mpsc vers l'interface : progression et résultat
```

---

## Installation et utilisation

### Utiliser la version portable

1. Télécharger `V-COMP-Windows-x64.zip`.
2. Extraire entièrement l'archive dans un dossier.
3. Conserver `V-COMP.exe` et le dossier `ffmpeg` ensemble.
4. Lancer `V-COMP.exe`.
5. Ajouter des vidéos avec le bouton prévu ou en les glissant dans la fenêtre.
6. Choisir la taille cible en Mo (9 Mo par défaut).
7. Cliquer sur **LANCER LA FILE**.

La version portable inclut le programme FFmpeg/FFprobe copié lors de sa préparation. Il n'est donc pas nécessaire d'installer Rust, Cargo ou FFmpeg séparément sur le PC qui exécute cette version, tant que les fichiers fournis restent dans la structure attendue.

### Où sont enregistrées les vidéos ?

Chaque résultat est enregistré dans le même dossier que sa vidéo originale. Le nom de sortie reprend le nom d'origine avec `_compressee.mp4` ajouté à la fin.

Le bouton **AFFICHER** ouvre le dossier du résultat dans l'Explorateur Windows.

---

## Développer et compiler le projet

### Prérequis pour le développement

- Windows 10 ou Windows 11 en 64 bits.
- [Rust et Cargo](https://www.rust-lang.org/tools/install).
- FFmpeg et FFprobe installés dans `C:\ffmpeg\bin` pour l'environnement de développement local.
- Les fichiers d'icône `assets/vcomp.png` et `assets/vcomp.ico`.

### Lancer en mode développement

Depuis le dossier du projet, qui contient `Cargo.toml` :

```powershell
cargo run
```

### Compiler en Release

```powershell
cargo build --release
```

### Préparer le dossier portable et le ZIP

Le script `prepare-vcomp-windows.ps1` doit se trouver à la racine du projet, à côté de `Cargo.toml`.

Il attend que les exécutables `ffmpeg.exe` et `ffprobe.exe` soient disponibles dans `C:\ffmpeg\bin`, puis compile la cible Windows x64, copie le contenu de ce dossier FFmpeg et prépare l'archive :

```powershell
powershell -ExecutionPolicy Bypass -File .\prepare-vcomp-windows.ps1
```

Les résultats sont créés dans `dist` :

```text
dist/
├── V-COMP/
│   ├── V-COMP.exe
│   ├── LISEZ-MOI.txt
│   └── ffmpeg/
│       ├── ffmpeg.exe
│       ├── ffprobe.exe
│       └── ... éventuelles DLL et fichiers associés
└── V-COMP-Windows-x64.zip
```

---

## Compatibilité et limites connues

- La version portable préparée par le script est destinée à **Windows x64**.
- Ce ZIP n'est pas une version macOS, Linux, Windows 32 bits ou Windows ARM64 native.
- Le dossier `ffmpeg` doit rester à côté de `V-COMP.exe`.
- La taille de sortie est approximative et peut différer légèrement de la cible demandée.
- Les formats de sortie sont MP4, avec vidéo H.264 et audio AAC lorsque la source contient une piste audio.
- Le bouton d'ouverture de résultat utilise l'Explorateur Windows.
- Le projet est un logiciel personnel et pédagogique ; il n'est pas présenté comme un encodeur professionnel ni comme un outil validé pour des usages critiques.

---

## Licences et redistribution

V-COMP s'appuie sur plusieurs projets tiers, notamment Rust, egui/eframe, rfd, winres et FFmpeg. Chaque dépendance conserve sa propre licence ; consulter les fichiers de licence et les informations fournies par les projets concernés avant toute redistribution.

La configuration exacte de FFmpeg copiée dans le dossier portable peut inclure `libx264`. Les conditions de redistribution dépendent de la manière dont cette version de FFmpeg a été compilée. Avant de partager le ZIP, vérifier les obligations applicables, conserver les notices nécessaires et fournir les sources correspondantes lorsque la licence l'exige.

- [Informations légales FFmpeg](https://ffmpeg.org/legal.html)
- [Documentation FFmpeg](https://ffmpeg.org/documentation.html)
- [Documentation Rust](https://doc.rust-lang.org/)
- [Documentation egui](https://docs.rs/egui/)
- [Documentation eframe](https://docs.rs/eframe/)
- [Documentation rfd](https://docs.rs/rfd/)

---



**V-COMP — un projet personnel réalisé en apprenant Rust avec l'aide de l'IA.**
