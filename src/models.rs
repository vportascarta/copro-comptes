use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AccountType {
    Checking,
    Savings,
    Other(String),
}

impl fmt::Display for AccountType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccountType::Checking => write!(f, "Chèques"),
            AccountType::Savings => write!(f, "Épargne"),
            AccountType::Other(s) => write!(f, "{}", s),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum AccountRole {
    Operations,
    FondsPrevoyance,
    FondsAutoAssurance,
    Ignorer,
}

impl AccountRole {
    pub const ALL: &'static [AccountRole] = &[
        AccountRole::Operations,
        AccountRole::FondsPrevoyance,
        AccountRole::FondsAutoAssurance,
        AccountRole::Ignorer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccountRole::Operations => "Compte opérations",
            AccountRole::FondsPrevoyance => "Fond de prévoyance",
            AccountRole::FondsAutoAssurance => "Fond d'auto-assurance",
            AccountRole::Ignorer => "Ignorer ce compte",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    pub id: String,
    pub bank_id: String,
    pub branch_id: String,
    pub account_type: AccountType,
    pub currency: String,
    pub balance: f64,
    /// Date du solde (DTASOF du LEDGERBAL)
    pub balance_date: chrono::NaiveDate,
    pub role: AccountRole,
}

/// Les catégories de transactions pour un syndicat de copropriété québécois
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Category {
    FraisCondo { nb_logements: u32, is_groupe: bool },
    Assurances,
    FraisSyndicatHorizontal,
    Interets,
    Travaux,
    TransfertFondPrevoyance,
    TransfertFondAutoAssurance,
    TransfertCompteOperation,
    UtilisationFondAutoAssurance,
    FraisBancaires,
    FraisAdministratifs,
    RemboursementMembre { membre: String },
    AutreRevenu,
    Ignorer,
}

impl Category {
    pub fn display_label(&self) -> String {
        match self {
            Category::FraisCondo { nb_logements, is_groupe } => {
                if *is_groupe {
                    format!("Frais de condo ({} logements, groupé)", nb_logements)
                } else {
                    format!("Frais de condo (unitaire, {} log. total)", nb_logements)
                }
            }
            Category::Assurances => "Assurances".into(),
            Category::FraisSyndicatHorizontal => "Frais syndicat horizontal".into(),
            Category::Interets => "Intérêts / Revenus".into(),
            Category::Travaux => "Travaux".into(),
            Category::TransfertFondPrevoyance => "Transfert → Fond de prévoyance".into(),
            Category::TransfertFondAutoAssurance => "Transfert → Fond d'auto-assurance".into(),
            Category::TransfertCompteOperation => "Transfert → Compte Opération".into(),
            Category::UtilisationFondAutoAssurance => "Utilisation Fond d'auto-assurance".into(),
            Category::FraisBancaires => "Frais bancaires".into(),
            Category::FraisAdministratifs => "Frais administratifs".into(),
            Category::RemboursementMembre { membre } => {
                format!("Remboursement membre: {}", membre)
            }
            Category::AutreRevenu => "Autre revenu".into(),
            Category::Ignorer => "Ignorer".into(),
        }
    }

    #[allow(dead_code)]
    pub fn is_revenue(&self) -> bool {
        matches!(
            self,
            Category::FraisCondo { .. } | Category::Interets | Category::AutreRevenu
        )
    }

    #[allow(dead_code)]
    pub fn is_fund_transfer(&self) -> bool {
        matches!(
            self,
            Category::TransfertFondPrevoyance
                | Category::TransfertFondAutoAssurance
                | Category::UtilisationFondAutoAssurance
                | Category::TransfertCompteOperation
        )
    }
}

/// Liste des catégories avec leur touche de raccourci
pub const CATEGORY_LIST: &[(&str, &str)] = &[
    ("1", "Frais de condo"),
    ("2", "Assurances"),
    ("3", "Frais syndicat horizontal"),
    ("4", "Intérêts / Revenus"),
    ("5", "Travaux"),
    ("6", "Transfert → Fond de prévoyance"),
    ("7", "Transfert → Fond d'auto-assurance"),
    ("8", "Transfert → Compte Opération"),
    ("9", "Utilisation Fond d'auto-assurance"),
    ("0", "Frais bancaires"),
    ("F", "Frais administratifs"),
    ("A", "Remboursement dépense d'un membre"),
    ("R", "Autre revenu"),
    ("I", "Ignorer cette transaction"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub date: NaiveDate,
    pub amount: f64,
    pub trntype: String,
    pub name: String,
    pub memo: String,
    pub category: Option<Category>,
    pub account_id: String,
}

#[derive(Debug, Clone, Default)]
pub struct FundBalances {
    pub fond_prevoyance_debut: f64,
    pub fond_auto_assurance_debut: f64,
    pub compte_operation_debut: f64,
}

#[derive(Debug, Clone, Default)]
pub struct ForecastData {
    pub inflation_pct: f64,
    pub planned_expenses: Vec<PlannedExpense>,
    pub target_fond_prevoyance: f64,
    pub new_condo_fee_per_unit: f64,
    pub nb_logements: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedExpense {
    pub description: String,
    pub amount: f64,
}
