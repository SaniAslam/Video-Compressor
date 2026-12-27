#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// V-COMP est prévu pour Windows. FFmpeg et FFprobe sont fournis à côté du .exe.
use eframe::egui;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

// Messages transmis du thread de compression vers l'interface.
enum WorkerMessage {
    Started(usize),
    Progress {
        index: usize,
        value: f32,
        phase: String,
    },
    Finished {
        index: usize,
        result: Result<PathBuf, String>,
    },
    QueueFinished,
}

struct VideoInfo {
    taille: f64,
    duree: f64,
}

struct QueueItem {
    path: PathBuf,
    status: String,
    phase: String,
    progression: f32,
    detail: String,
    termine: bool,
    sortie: Option<PathBuf>,
    taille_originale: Option<f64>,
    taille_finale: Option<f64>,
}

impl QueueItem {
    fn new(path: PathBuf) -> Self {
        let taille_originale = fs::metadata(&path)
            .ok()
            .map(|metadata| metadata.len() as f64 / 1_048_576.0);

        Self {
            path,
            status: "EN ATTENTE".to_string(),
            phase: String::new(),
            progression: 0.0,
            detail: String::new(),
            termine: false,
            sortie: None,
            taille_originale,
            taille_finale: None,
        }
    }
}

struct VideoCompressor {
    queue: Vec<QueueItem>,
    taille_cible: String,
    alerte: String,
    en_cours: bool,
    statut_global: String,
    reception: Option<Receiver<WorkerMessage>>,
    debut: Option<Instant>,
}

impl Default for VideoCompressor {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            taille_cible: "9".to_string(),
            alerte: String::new(),
            en_cours: false,
            statut_global: "SYSTEM READY".to_string(),
            reception: None,
            debut: None,
        }
    }
}

impl VideoCompressor {
    // Ajoute un fichier vidéo à la file sans créer de doublon.
    fn ajouter_fichier(&mut self, path: PathBuf) {
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let format_valide = matches!(
            extension.as_str(),
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "m4v"
        );

        if format_valide && !self.queue.iter().any(|item| item.path == path) {
            self.queue.push(QueueItem::new(path));
        }
    }

    // Calcule l'avancement moyen de tous les fichiers de la file.
    fn progression_globale(&self) -> f32 {
        if self.queue.is_empty() {
            return 0.0;
        }

        let total: f32 = self
            .queue
            .iter()
            .map(|item| {
                if item.termine {
                    1.0
                } else {
                    item.progression
                }
            })
            .sum();

        total / self.queue.len() as f32
    }

    // Démarre la file dans un thread séparé pour garder l'interface réactive.
    fn lancer_file(&mut self) {
        let taille = self.taille_cible.replace(',', ".");

        match taille.parse::<f64>() {
            Ok(valeur) if valeur > 0.0 => {}
            _ => {
                self.alerte = "Entre une taille valide supérieure à 0 Mo.".to_string();
                return;
            }
        }

        let travail: Vec<(usize, PathBuf)> = self
            .queue
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.termine)
            .map(|(index, item)| (index, item.path.clone()))
            .collect();

        if travail.is_empty() {
            return;
        }

        for item in &mut self.queue {
            if !item.termine {
                item.status = "EN ATTENTE".to_string();
                item.phase.clear();
                item.progression = 0.0;
                item.detail.clear();
                item.sortie = None;
                item.taille_finale = None;
            }
        }

        self.alerte.clear();
        self.en_cours = true;
        self.statut_global = "PROCESSING".to_string();
        self.debut = Some(Instant::now());

        let taille_cible = taille;
        let (tx, rx) = mpsc::channel();
        self.reception = Some(rx);

        thread::spawn(move || {
            // Les vidéos sont compressées l'une après l'autre, dans l'ordre de la file.
            for (index, chemin) in travail {
                let _ = tx.send(WorkerMessage::Started(index));

                let resultat = compresser_video(&chemin, &taille_cible, index, &tx);

                let _ = tx.send(WorkerMessage::Finished {
                    index,
                    result: resultat,
                });
            }

            let _ = tx.send(WorkerMessage::QueueFinished);
        });
    }
}

fn main() -> eframe::Result<()> {
    // Le PNG définit l'icône de la fenêtre, de la barre des tâches et d'Alt+Tab.
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/vcomp.png"))
        .expect("Impossible de charger assets/vcomp.png");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("V-COMP")
            .with_inner_size([1000.0, 760.0])
            .with_min_inner_size([560.0, 420.0])
            .with_icon(icon),
        ..Default::default()
    };

    eframe::run_native(
        "V-COMP",
        options,
        Box::new(|_cc| Ok(Box::new(VideoCompressor::default()))),
    )
}

impl eframe::App for VideoCompressor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Palette sombre, ivoire et dorée inspirée de NieR:Automata.
        let noir = egui::Color32::from_rgb(25, 25, 23);
        let panneau = egui::Color32::from_rgb(35, 34, 30);
        let ivoire = egui::Color32::from_rgb(220, 214, 194);
        let or = egui::Color32::from_rgb(202, 180, 125);
        let gris = egui::Color32::from_rgb(145, 140, 126);
        let vert = egui::Color32::from_rgb(160, 190, 135);
        let rouge = egui::Color32::from_rgb(205, 115, 100);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = noir;
        visuals.window_fill = panneau;
        visuals.override_text_color = Some(ivoire);
        visuals.widgets.noninteractive.bg_fill = panneau;
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, ivoire);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(57, 55, 48);
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, ivoire);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(105, 91, 61);
        visuals.widgets.active.bg_fill = or;
        visuals.selection.bg_fill = or;

        ui.ctx().set_visuals(visuals);
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);

        // Récupère les fichiers glissés-déposés dans la fenêtre.
        let fichiers_deposes = ui.ctx().input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|fichier| fichier.path().to_path_buf())
                .collect::<Vec<_>>()
        });

        let fichiers_survoles = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());

        if !self.en_cours {
            for fichier in fichiers_deposes {
                self.ajouter_fichier(fichier);
            }
        }

        // Récupère les messages envoyés par le thread FFmpeg.
        let messages: Vec<WorkerMessage> = self
            .reception
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();

        for message in messages {
            match message {
                WorkerMessage::Started(index) => {
                    if let Some(item) = self.queue.get_mut(index) {
                        item.status = "EN COURS".to_string();
                        item.phase = "INITIALISATION".to_string();
                    }
                }
                WorkerMessage::Progress {
                    index,
                    value,
                    phase,
                } => {
                    if let Some(item) = self.queue.get_mut(index) {
                        item.progression = value;
                        item.phase = phase;
                    }
                }
                WorkerMessage::Finished { index, result } => {
                    if let Some(item) = self.queue.get_mut(index) {
                        item.termine = true;

                        match result {
                            Ok(sortie) => {
                                item.status = "TERMINÉ".to_string();
                                item.progression = 1.0;
                                let nom = sortie
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| sortie.display().to_string());
                                item.detail = format!("Fichier créé : {}", nom);
                                item.taille_finale = fs::metadata(&sortie)
                                    .ok()
                                    .map(|metadata| metadata.len() as f64 / 1_048_576.0);
                                item.sortie = Some(sortie);
                            }
                            Err(message) => {
                                item.status = "ÉCHEC".to_string();
                                item.detail = message;
                                item.sortie = None;
                            }
                        }
                    }
                }
                WorkerMessage::QueueFinished => {
                    self.en_cours = false;
                    self.statut_global = "FILE TERMINÉE".to_string();
                    self.reception = None;
                }
            }
        }

        if self.en_cours {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

        // Zone défilante principale : rien ne disparaît lorsque la fenêtre est petite.
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let largeur = ui.available_width();
                ui.set_width(largeur);
                ui.add_space(12.0);

                // En-tête responsive.
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("V-COMP")
                                .size(32.0)
                                .strong()
                                .color(or),
                        );
                        ui.label(
                            egui::RichText::new("VIDEO PROCESSING UNIT")
                                .size(11.0)
                                .color(gris),
                        );
                    });

                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("UNIT 01  //  RUST")
                            .size(12.0)
                            .color(or),
                    );
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(10.0);

                // Zone d'ajout de fichiers.
                ui.group(|ui| {
                    let largeur_zone = ui.available_width();
                    ui.set_width(largeur_zone);
                    ui.vertical_centered(|ui| {
                        ui.add_space(10.0);

                        let titre = if fichiers_survoles {
                            "RELÂCHE POUR AJOUTER LES VIDÉOS"
                        } else {
                            "DROP VIDEO FILES"
                        };

                        ui.label(
                            egui::RichText::new(titre)
                                .size(20.0)
                                .strong()
                                .color(or),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Glisse tes fichiers ici ou sélectionne-les depuis ton ordinateur.",
                            )
                            .size(12.0)
                            .color(gris),
                        );

                        ui.add_space(8.0);

                        let largeur_bouton = ui.available_width().min(420.0).max(100.0);
                        let ajouter = ui.add_enabled(
                            !self.en_cours,
                            egui::Button::new(
                                egui::RichText::new("+  AJOUTER DES VIDÉOS")
                                    .size(16.0)
                                    .strong(),
                            )
                            .fill(or)
                            .min_size(egui::vec2(largeur_bouton, 52.0)),
                        );

                        if ajouter.clicked() {
                            if let Some(fichiers) = rfd::FileDialog::new()
                                .add_filter(
                                    "Vidéos",
                                    &["mp4", "mkv", "avi", "mov", "webm", "m4v"],
                                )
                                .pick_files()
                            {
                                for fichier in fichiers {
                                    self.ajouter_fichier(fichier);
                                }
                            }
                        }

                        ui.add_space(10.0);
                    });
                });

                ui.add_space(10.0);

                // Paramètres de compression.
                ui.group(|ui| {
                    let largeur_zone = ui.available_width();
                    ui.set_width(largeur_zone);
                    ui.label(
                        egui::RichText::new("01  /  COMPRESSION SETTINGS")
                            .size(14.0)
                            .strong()
                            .color(or),
                    );
                    ui.add_space(5.0);

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("TAILLE FINALE")
                                .size(13.0)
                                .strong(),
                        );
                        ui.add_enabled(
                            !self.en_cours,
                            egui::TextEdit::singleline(&mut self.taille_cible)
                                .desired_width(85.0),
                        );
                        ui.label("Mo");
                        ui.label(
                            egui::RichText::new("Valeur par défaut : 9 Mo")
                                .size(11.0)
                                .color(gris),
                        );
                    });
                });

                ui.add_space(10.0);

                // En-tête de la file d'attente.
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("02  /  COMPRESSION QUEUE")
                            .size(14.0)
                            .strong()
                            .color(or),
                    );
                    ui.label(format!("{} FICHIER(S)", self.queue.len()));
                    ui.add_enabled_ui(!self.en_cours && !self.queue.is_empty(), |ui| {
                        if ui.button("VIDER LA FILE").clicked() {
                            self.queue.clear();
                            self.alerte.clear();
                        }
                    });
                });

                if self.queue.is_empty() {
                    ui.group(|ui| {
                        let largeur_zone = ui.available_width();
                        ui.set_width(largeur_zone);
                        ui.vertical_centered(|ui| {
                            ui.add_space(20.0);
                            ui.label(
                                egui::RichText::new("AUCUNE VIDÉO DANS LA FILE")
                                    .size(14.0)
                                    .color(gris),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "Ajoute une ou plusieurs vidéos pour commencer.",
                                )
                                .size(11.0)
                                .color(gris),
                            );
                            ui.add_space(20.0);
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            for (index, item) in self.queue.iter().enumerate() {
                                let nom = item
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| item.path.display().to_string());

                                let couleur_statut = match item.status.as_str() {
                                    "EN COURS" => or,
                                    "TERMINÉ" => vert,
                                    "ÉCHEC" => rouge,
                                    _ => gris,
                                };

                                ui.group(|ui| {
                                    let largeur_zone = ui.available_width();
                                    ui.set_width(largeur_zone);

                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("{:02}", index + 1))
                                                .color(or)
                                                .strong(),
                                        );

                                        ui.vertical(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(nom)
                                                        .strong()
                                                        .size(13.0),
                                                )
                                                .wrap(),
                                            );

                                            if !item.phase.is_empty() {
                                                ui.label(
                                                    egui::RichText::new(&item.phase)
                                                        .size(10.0)
                                                        .color(gris),
                                                );
                                            }
                                        });

                                        ui.label(
                                            egui::RichText::new(&item.status)
                                                .strong()
                                                .color(couleur_statut),
                                        );

                                        // Ouvre l'Explorateur en sélectionnant le fichier compressé.
                                        if let Some(sortie) = &item.sortie {
                                            if ui.button("AFFICHER").clicked() {
                                                afficher_dans_explorateur(sortie);
                                            }
                                        }
                                    });

                                    // Affiche la taille d'origine et la taille compressée.
                                    ui.horizontal_wrapped(|ui| {
                                        if let Some(originale) = item.taille_originale {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "AVANT : {:.2} Mo",
                                                    originale
                                                ))
                                                .size(11.0)
                                                .color(gris),
                                            );
                                        }

                                        if let Some(finale) = item.taille_finale {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "APRÈS : {:.2} Mo",
                                                    finale
                                                ))
                                                .size(11.0)
                                                .strong()
                                                .color(vert),
                                            );

                                            if let Some(originale) = item.taille_originale {
                                                if originale > 0.0 {
                                                    let reduction =
                                                        (1.0 - finale / originale) * 100.0;
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "RÉDUCTION : {:.1} %",
                                                            reduction
                                                        ))
                                                        .size(11.0)
                                                        .color(or),
                                                    );
                                                }
                                            }
                                        } else if item.taille_originale.is_some() {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "CIBLE : {} Mo",
                                                    self.taille_cible
                                                ))
                                                .size(11.0)
                                                .color(gris),
                                            );
                                        }
                                    });

                                    if item.status == "EN COURS" {
                                        ui.add(
                                            egui::ProgressBar::new(item.progression)
                                                .show_percentage()
                                                .desired_height(12.0),
                                        );
                                    }

                                    if !item.detail.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&item.detail)
                                                    .size(10.0)
                                                    .color(if item.status == "ÉCHEC" {
                                                        rouge
                                                    } else {
                                                        vert
                                                    }),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });

                                ui.add_space(3.0);
                            }
                        });
                }

                ui.add_space(10.0);

                // Progression générale.
                ui.group(|ui| {
                    let largeur_zone = ui.available_width();
                    ui.set_width(largeur_zone);
                    ui.label(
                        egui::RichText::new("03  /  PROCESS MONITOR")
                            .size(14.0)
                            .strong()
                            .color(or),
                    );

                    ui.horizontal_wrapped(|ui| {
                        ui.label("STATUS :");
                        ui.label(
                            egui::RichText::new(&self.statut_global)
                                .strong()
                                .color(or),
                        );
                    });

                    ui.add(
                        egui::ProgressBar::new(self.progression_globale())
                            .show_percentage()
                            .desired_height(20.0),
                    );

                    if self.en_cours {
                        if let Some(debut) = self.debut {
                            let ecoule = debut.elapsed().as_secs_f64();
                            let progression = self.progression_globale() as f64;

                            if progression > 0.0 {
                                let restant = ecoule * (1.0 - progression) / progression;
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "ÉCOULÉ : {:.0} s  /  RESTANT ESTIMÉ : {:.0} s",
                                            ecoule, restant
                                        ))
                                        .size(11.0)
                                        .color(gris),
                                    )
                                    .wrap(),
                                );
                            }
                        }
                    }
                });

                ui.add_space(10.0);

                // Bouton principal pleine largeur.
                let fichiers_en_attente = self.queue.iter().any(|item| !item.termine);
                let largeur_lancer = ui.available_width().max(100.0);

                let lancer = ui.add_enabled(
                    !self.en_cours && fichiers_en_attente,
                    egui::Button::new(
                        egui::RichText::new("LANCER LA FILE  ▶")
                            .size(18.0)
                            .strong()
                            .color(noir),
                    )
                    .fill(or)
                    .min_size(egui::vec2(largeur_lancer, 58.0)),
                );

                if lancer.clicked() {
                    self.lancer_file();
                }

                if !self.alerte.is_empty() {
                    ui.colored_label(rouge, &self.alerte);
                }

                ui.add_space(12.0);
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("V-COMP  //  NIE​R-INSPIRED INTERFACE")
                            .size(10.0)
                            .color(gris),
                    );
                    ui.label(
                        egui::RichText::new("VERSION 0.6")
                            .size(10.0)
                            .color(gris),
                    );
                });
                ui.add_space(8.0);
            });
    }
}

// Trouve FFmpeg/FFprobe à côté de l'application.
// En développement uniquement, garde le chemin local de ta machine comme secours.
fn trouver_outil(nom: &str) -> Result<PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|e| format!("Impossible de localiser V-COMP : {}", e))?;

    let dossier_application = executable
        .parent()
        .ok_or("Impossible de trouver le dossier de V-COMP.")?;

    let nom_exe = format!("{}.exe", nom);

    // Les deux organisations de dossier sont acceptées.
    let candidats = [
        dossier_application.join("ffmpeg").join(&nom_exe),
        dossier_application.join("ffmpeg").join("bin").join(&nom_exe),
    ];

    for candidat in candidats {
        if candidat.is_file() {
            return Ok(candidat);
        }
    }

    // Ce chemin n'est utilisé que lorsque tu lances cargo run en mode Debug.
    #[cfg(debug_assertions)]
    {
        let chemin_developpement = PathBuf::from(r"C:\ffmpeg\bin").join(&nom_exe);
        if chemin_developpement.is_file() {
            return Ok(chemin_developpement);
        }
    }

    Err(format!(
        "{} est introuvable. Place {} dans le dossier ffmpeg situé à côté de V-COMP.exe.",
        nom_exe, nom_exe
    ))
}

// Récupère la taille et la durée avec FFprobe.
fn lire_infos_video(chemin: &Path) -> Result<VideoInfo, String> {
    let ffprobe = trouver_outil("ffprobe")?;
    let resultat = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(chemin)
        .output()
        .map_err(|e| format!("Impossible de lancer FFprobe : {}", e))?;

    if !resultat.status.success() {
        return Err("Impossible de lire la vidéo.".to_string());
    }

    let duree = String::from_utf8_lossy(&resultat.stdout)
        .trim()
        .parse::<f64>()
        .map_err(|_| "Durée vidéo invalide.".to_string())?;

    let metadata = fs::metadata(chemin)
        .map_err(|e| format!("Impossible de lire le fichier : {}", e))?;

    if duree <= 0.0 {
        return Err("Durée vidéo invalide.".to_string());
    }

    Ok(VideoInfo {
        taille: metadata.len() as f64 / 1_048_576.0,
        duree,
    })
}

// Exécute une passe FFmpeg et récupère sa progression.
fn executer_passe(
    arguments: Vec<String>,
    duree: f64,
    index: usize,
    debut: f32,
    amplitude: f32,
    tx: &Sender<WorkerMessage>,
    phase: &str,
) -> Result<(), String> {
    let ffmpeg = trouver_outil("ffmpeg")?;
    let mut processus = Command::new(ffmpeg)
        .args(&arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("Impossible de lancer FFmpeg : {}", e))?;

    let stdout = processus
        .stdout
        .take()
        .ok_or("Impossible de lire la progression FFmpeg.")?;

    let lecteur = BufReader::new(stdout);

    for ligne in lecteur.lines() {
        let ligne = ligne.map_err(|e| format!("Erreur de lecture FFmpeg : {}", e))?;

        if let Some(valeur) = ligne.strip_prefix("out_time_us=") {
            if let Ok(microsecondes) = valeur.parse::<f64>() {
                if microsecondes >= 0.0 {
                    let temps = microsecondes / 1_000_000.0;
                    let avancement = (temps / duree).clamp(0.0, 1.0) as f32;
                    let progression = debut + avancement * amplitude;

                    let _ = tx.send(WorkerMessage::Progress {
                        index,
                        value: progression,
                        phase: phase.to_string(),
                    });
                }
            }
        }
    }

    let statut = processus
        .wait()
        .map_err(|e| format!("Erreur processus FFmpeg : {}", e))?;

    if !statut.success() {
        return Err(format!("Échec de {}", phase));
    }

    Ok(())
}

// Compresse une seule vidéo en deux passes et renvoie le chemin du fichier créé.
fn compresser_video(
    chemin: &Path,
    cible: &str,
    index: usize,
    tx: &Sender<WorkerMessage>,
) -> Result<PathBuf, String> {
    let taille_cible = cible
        .parse::<f64>()
        .map_err(|_| "Taille cible invalide.".to_string())?;

    let infos = lire_infos_video(chemin)?;

    if taille_cible >= infos.taille {
        return Err(format!(
            "La vidéo fait déjà {:.2} Mo, donc elle est sous la cible.",
            infos.taille
        ));
    }

    // Réserve 5 % pour les variations et 128 kb/s pour l'audio.
    let taille_bits = taille_cible * 1_000_000.0 * 8.0 * 0.95;
    let debit_video = (taille_bits / infos.duree / 1000.0) - 128.0;

    if debit_video <= 0.0 {
        return Err("La taille cible est trop faible pour cette durée.".to_string());
    }

    let debit_video = format!("{:.0}k", debit_video);

    let nom = chemin
        .file_stem()
        .ok_or("Nom de fichier invalide.")?
        .to_string_lossy();

    let dossier = chemin.parent().unwrap_or(Path::new("."));
    let sortie = dossier.join(format!("{}_compressee.mp4", nom));

    // Chaque vidéo utilise son propre fichier de statistiques temporaire.
    // Il est placé à côté du résultat, et non dans C:\ffmpeg.
    let passlog_prefix = dossier.join(format!("{}_vcomp_pass", nom));
    let passlog_argument = passlog_prefix.to_string_lossy().to_string();

    let chemin_entree = chemin.to_string_lossy().to_string();
    let chemin_sortie = sortie.to_string_lossy().to_string();

    // Première passe : analyse de la vidéo.
    let premiere_passe = vec![
        "-y".into(),
        "-i".into(),
        chemin_entree.clone(),
        "-c:v".into(),
        "libx264".into(),
        "-b:v".into(),
        debit_video.clone(),
        "-preset".into(),
        "veryfast".into(),
        "-x264-params".into(),
        "weightp=2".into(),
        "-pass".into(),
        "1".into(),
        "-passlogfile".into(),
        passlog_argument.clone(),
        "-an".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-f".into(),
        "null".into(),
        "NUL".into(),
    ];

    executer_passe(
        premiere_passe,
        infos.duree,
        index,
        0.0,
        0.5,
        tx,
        "PREMIÈRE PASSE / ANALYSE",
    )?;

    // Deuxième passe : création de la vidéo compressée.
    let deuxieme_passe = vec![
        "-y".into(),
        "-i".into(),
        chemin_entree,
        "-c:v".into(),
        "libx264".into(),
        "-b:v".into(),
        debit_video,
        "-preset".into(),
        "veryfast".into(),
        "-x264-params".into(),
        "weightp=2".into(),
        "-pass".into(),
        "2".into(),
        "-passlogfile".into(),
        passlog_argument.clone(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "128k".into(),
        "-movflags".into(),
        "+faststart".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        chemin_sortie,
    ];

    executer_passe(
        deuxieme_passe,
        infos.duree,
        index,
        0.5,
        0.5,
        tx,
        "DEUXIÈME PASSE / COMPRESSION",
    )?;

    // Vérifie que le fichier compressé a bien été créé.
    fs::metadata(&sortie).map_err(|e| format!("Erreur fichier final : {}", e))?;

    // Supprime les statistiques temporaires créées par l'encodage en deux passes.
    let log_x264 = PathBuf::from(format!("{}-0.log", passlog_argument));
    let log_mbtree = PathBuf::from(format!("{}-0.log.mbtree", passlog_argument));
    let _ = fs::remove_file(log_x264);
    let _ = fs::remove_file(log_mbtree);

    Ok(sortie)
}

// Ouvre le dossier qui contient le fichier compressé.
fn afficher_dans_explorateur(chemin: &Path) {
    let dossier = chemin.parent().unwrap_or(Path::new("."));
    let _ = Command::new("explorer.exe").arg(dossier).spawn();
}
