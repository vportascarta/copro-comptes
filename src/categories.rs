use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::models::Category;

/// Entrée mémorisée pour une description de transaction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub category_key: u8,
    pub nb_logements: Option<u32>,
    pub is_groupe: Option<bool>,
    pub membre_name: Option<String>,
}

impl MemoryEntry {
    pub fn to_category(&self) -> Option<Category> {
        match self.category_key {
            1 => Some(Category::FraisCondo {
                nb_logements: self.nb_logements.unwrap_or(1),
                is_groupe: self.is_groupe.unwrap_or(false),
            }),
            2 => Some(Category::Assurances),
            3 => Some(Category::FraisSyndicatHorizontal),
            4 => Some(Category::Interets),
            5 => Some(Category::Travaux),
            6 => Some(Category::TransfertFondPrevoyance),
            7 => Some(Category::TransfertFondAutoAssurance),
            8 => Some(Category::TransfertCompteOperation),
            9 => Some(Category::UtilisationFondAutoAssurance),
            10 => Some(Category::FraisBancaires),
            11 => Some(Category::FraisAdministratifs),
            12 => Some(Category::RemboursementMembre {
                membre: self.membre_name.clone().unwrap_or_default(),
            }),
            13 => Some(Category::AutreRevenu),
            14 => Some(Category::Ignorer),
            _ => None,
        }
    }
}

pub fn category_to_entry(cat: &Category) -> MemoryEntry {
    match cat {
        Category::FraisCondo { nb_logements, is_groupe } => MemoryEntry {
            category_key: 1,
            nb_logements: Some(*nb_logements),
            is_groupe: Some(*is_groupe),
            membre_name: None,
        },
        Category::Assurances => simple(2),
        Category::FraisSyndicatHorizontal => simple(3),
        Category::Interets => simple(4),
        Category::Travaux => simple(5),
        Category::TransfertFondPrevoyance => simple(6),
        Category::TransfertFondAutoAssurance => simple(7),
        Category::TransfertCompteOperation => simple(8),
        Category::UtilisationFondAutoAssurance => simple(9),
        Category::FraisBancaires => simple(10),
        Category::FraisAdministratifs => simple(11),
        Category::RemboursementMembre { membre } => MemoryEntry {
            category_key: 12,
            nb_logements: None,
            is_groupe: None,
            membre_name: Some(membre.clone()),
        },
        Category::AutreRevenu => simple(13),
        Category::Ignorer => simple(14),
    }
}

fn simple(key: u8) -> MemoryEntry {
    MemoryEntry {
        category_key: key,
        nb_logements: None,
        is_groupe: None,
        membre_name: None,
    }
}

/// Mémoire de catégorisation — persiste entre les sessions.
/// Stockée dans le répertoire de configuration de l'utilisateur.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CategoryMemory {
    entries: HashMap<String, MemoryEntry>,
}

impl CategoryMemory {
    /// Charge la mémoire depuis le fichier de configuration.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Sauvegarde la mémoire dans le fichier de configuration.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    /// Recherche une catégorie mémorisée par nom de transaction.
    pub fn lookup(&self, name: &str) -> Option<Category> {
        self.entries.get(&normalize(name))?.to_category()
    }

    /// Mémorise un choix de catégorie pour un nom de transaction.
    pub fn remember(&mut self, name: &str, category: &Category) {
        // Ne pas mémoriser "Ignorer" pour éviter d'ignorer automatiquement
        // des transactions futures avec le même nom
        if matches!(category, Category::Ignorer) {
            return;
        }
        self.entries.insert(normalize(name), category_to_entry(category));
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

fn normalize(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Retourne le chemin du fichier de mémoire selon la plateforme.
pub fn memory_file_path() -> std::path::PathBuf {
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    config_dir
        .join("copro-comptes")
        .join("categories_memory.json")
}
