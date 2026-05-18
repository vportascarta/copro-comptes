use std::path::PathBuf;

use crate::clog;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use chrono::{Datelike, NaiveDate};

use crate::categories::{memory_file_path, CategoryMemory};
use crate::models::{
    AccountInfo, AccountRole, AccountType, Category, ForecastData, FundBalances, PlannedExpense,
    Transaction,
};
use crate::ofx;

// ─── Sous-états de la catégorisation ────────────────────────────────────────
#[derive(Debug, Clone)]
pub enum CategorizingStep {
    ChooseCategory,
    AskNbLogements,
    AskGroupe { nb: u32 },
    AskMembre,
}

// ─── Étapes du prévisionnel ──────────────────────────────────────────────────
#[derive(Debug, Clone)]
pub enum ForecastStep {
    Inflation,
    CondoFee,
    TargetPrevoyance,
    ExpenseDesc,
    ExpenseAmount { desc: String },
}

// ─── Écran courant ────────────────────────────────────────────────────────────
#[derive(Debug)]
pub enum Screen {
    Welcome,
    FolderPicker,
    YearStart,
    Parsing { message: String },
    AccountMapping { selected: usize, role_idx: usize },
    Categorizing { idx: usize, step: CategorizingStep },
    FundBalances { step: u8 },
    ForecastPrompt,
    ForecastInput { step: ForecastStep },
    Generating,
    Done { output_path: String },
    Error { message: String },
}

pub struct App {
    pub screen: Screen,
    pub should_quit: bool,
    /// Demander au main loop d'ouvrir la boîte de dialogue native
    pub request_folder_dialog: bool,

    // Données chargées
    pub folder_path: Option<PathBuf>,
    pub transactions: Vec<Transaction>,
    pub accounts: Vec<AccountInfo>,
    pub year: i32,
    /// Mois de début de l'exercice financier (1=janvier, 4=avril, etc.)
    pub fiscal_start_month: u32,
    /// Premier jour du mois de la transaction la plus ancienne
    pub period_start: NaiveDate,
    /// Dernier jour de la dernière transaction
    pub period_end: NaiveDate,

    // Mémoire de catégorisation
    pub memory: CategoryMemory,
    pub memory_path: PathBuf,

    // Saisie courante (texte)
    pub input_buffer: String,

    // Balances des fonds
    pub fund_balances: FundBalances,

    // Données prévisionnel en construction
    pub forecast_partial: ForecastData,

    // Résultat final
    pub forecast: Option<ForecastData>,

    // Message de statut / suggestion
    pub suggestion: Option<Category>,

    // Nom du syndicat (demandé une fois)
    pub syndicat_name: String,
}

impl App {
    pub fn new() -> Self {
        let memory_path = memory_file_path();
        let memory = CategoryMemory::load(&memory_path);
        Self {
            screen: Screen::Welcome,
            should_quit: false,
            request_folder_dialog: false,
            folder_path: None,
            transactions: Vec::new(),
            accounts: Vec::new(),
            year: chrono::Local::now().year(),
            fiscal_start_month: 1,
            period_start: NaiveDate::from_ymd_opt(chrono::Local::now().year(), 1, 1).unwrap(),
            period_end: NaiveDate::from_ymd_opt(chrono::Local::now().year(), 12, 31).unwrap(),
            memory,
            memory_path,
            input_buffer: String::new(),
            fund_balances: FundBalances::default(),
            forecast_partial: ForecastData::default(),
            forecast: None,
            suggestion: None,
            syndicat_name: String::from("Syndicat de copropriété"),
        }
    }

    // ── Gestionnaire principal des touches ────────────────────────────────────
    pub fn handle_key(&mut self, key: KeyEvent) {
        // Ctrl+Q ou Ctrl+C = quitter partout
        if key.modifiers == KeyModifiers::CONTROL
            && (key.code == KeyCode::Char('q') || key.code == KeyCode::Char('c'))
        {
            self.should_quit = true;
            return;
        }

        match &self.screen {
            Screen::Welcome => self.handle_welcome(key),
            Screen::FolderPicker => self.handle_folder_picker(key),
            Screen::YearStart => self.handle_year_start(key),
            Screen::AccountMapping { .. } => self.handle_account_mapping(key),
            Screen::Categorizing { .. } => self.handle_categorizing(key),
            Screen::FundBalances { .. } => self.handle_fund_balances(key),
            Screen::ForecastPrompt => self.handle_forecast_prompt(key),
            Screen::ForecastInput { .. } => self.handle_forecast_input(key),
            Screen::Done { .. } | Screen::Error { .. } => {
                if matches!(key.code, KeyCode::Char('q') | KeyCode::Enter | KeyCode::Esc) {
                    self.should_quit = true;
                }
            }
            _ => {}
        }
    }

    // ── Welcome ───────────────────────────────────────────────────────────────
    fn handle_welcome(&mut self, key: KeyEvent) {
        if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
            self.screen = Screen::FolderPicker;
            self.input_buffer.clear();
        }
    }

    // ── Sélection du dossier ──────────────────────────────────────────────────
    fn handle_folder_picker(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => {
                let path = PathBuf::from(self.input_buffer.trim());
                if path.is_dir() {
                    self.start_parsing(path);
                } else if self.input_buffer.trim().is_empty() {
                    // Demander la boîte de dialogue native si le champ est vide
                    self.request_folder_dialog = true;
                } else {
                    self.screen = Screen::Error {
                        message: format!(
                            "Dossier introuvable:\n{}\n\nVérifiez le chemin et réessayez.",
                            self.input_buffer.trim()
                        ),
                    };
                }
            }
            KeyCode::Char('f') | KeyCode::F(1) if self.input_buffer.is_empty() => {
                self.request_folder_dialog = true;
            }
            KeyCode::Char(c) => {
                self.input_buffer.push(c);
            }
            KeyCode::Backspace => {
                self.input_buffer.pop();
            }
            KeyCode::Esc => {
                self.screen = Screen::Welcome;
            }
            _ => {}
        }
    }

    /// Lance la lecture après confirmation du mois de début
    fn handle_year_start(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => {
                let month: u32 = self.input_buffer.trim().parse().unwrap_or(1).clamp(1, 12);
                self.fiscal_start_month = month;
                self.input_buffer.clear();
                let folder = self.folder_path.as_ref().unwrap().clone();
                self.screen = Screen::Parsing {
                    message: format!("Lecture des fichiers OFX...\nExercice débutant en {}", french_month_name(month)),
                };
                let _ = folder; // sera utilisé dans do_parse
            }
            KeyCode::Char(c) if c.is_ascii_digit() => {
                // Maximum 2 chiffres
                if self.input_buffer.len() < 2 {
                    self.input_buffer.push(c);
                }
            }
            KeyCode::Backspace => { self.input_buffer.pop(); }
            KeyCode::Esc => {
                self.screen = Screen::FolderPicker;
            }
            _ => {}
        }
    }

    /// Appelé par main.rs après avoir obtenu un dossier via la boîte de dialogue native
    pub fn set_folder_from_dialog(&mut self, path: PathBuf) {
        self.start_parsing(path);
    }

    fn start_parsing(&mut self, path: PathBuf) {
        self.folder_path = Some(path);
        self.input_buffer.clear();
        self.screen = Screen::YearStart;
    }

    /// Lance le parsage des fichiers OFX (appelé depuis main.rs)
    pub fn do_parse(&mut self) {
        let folder = match &self.folder_path {
            Some(p) => p.clone(),
            None => {
                self.screen = Screen::Error {
                    message: "Aucun dossier sélectionné.".into(),
                };
                return;
            }
        };

        // Initialiser le journal dans le dossier OFX
        crate::log::init(&folder);
        clog!("do_parse: lecture du dossier {}", folder.display());

        match ofx::parse_folder(&folder) {
            Ok(data) => {
                self.transactions = data.transactions;
                self.accounts = data.accounts;

                clog!("do_parse: {} transactions, {} comptes", self.transactions.len(), self.accounts.len());

                // Détecter l'année depuis la première transaction,
                // puis calculer period_start à partir du mois fiscal configuré
                if let Some(txn) = self.transactions.iter().min_by_key(|t| t.date) {
                    // Année = année de la première transaction.
                    // Si le mois fiscal commence en juillet et la première transaction
                    // est en juillet 2024, period_start = 2024-07-01.
                    let mut year = txn.date.year();
                    let fsm = self.fiscal_start_month;
                    // Si la première transaction est dans un mois antérieur au mois
                    // fiscal (ex: janvier quand l'exercice commence en avril),
                    // le mois fiscal a commencé l'année d'avant.
                    if txn.date.month() < fsm {
                        year -= 1;
                    }
                    self.year = year;
                    self.period_start = NaiveDate::from_ymd_opt(year, fsm, 1)
                        .unwrap_or(txn.date);
                    clog!("do_parse: année={}, début période={} (mois fiscal={})", self.year, self.period_start, fsm);
                }
                if let Some(txn) = self.transactions.iter().max_by_key(|t| t.date) {
                    self.period_end = txn.date;
                    clog!("do_parse: fin période={}", self.period_end);
                }

                // Attribuer des rôles par défaut selon le type de compte
                let mut checking_idx = 0usize;
                let mut savings_idx = 0usize;
                for account in &mut self.accounts {
                    account.role = match &account.account_type {
                        AccountType::Checking => {
                            checking_idx += 1;
                            if checking_idx == 1 { AccountRole::Operations } else { AccountRole::Ignorer }
                        }
                        AccountType::Savings => {
                            savings_idx += 1;
                            match savings_idx {
                                1 => AccountRole::FondsPrevoyance,
                                2 => AccountRole::FondsAutoAssurance,
                                _ => AccountRole::Ignorer,
                            }
                        }
                        _ => AccountRole::Ignorer,
                    };
                    clog!("do_parse: compte {} → rôle {}", account.id, account.role.label());
                }

                // Déterminer l'écran suivant
                if self.accounts.len() <= 1 {
                    if let Some(acc) = self.accounts.first_mut() {
                        acc.role = AccountRole::Operations;
                    }
                    self.start_categorizing();
                } else {
                    // role_idx initialisé sur le rôle réel du premier compte
                    let initial_ri = role_idx_of(self.accounts[0].role);
                    self.screen = Screen::AccountMapping {
                        selected: 0,
                        role_idx: initial_ri,
                    };
                }
            }
            Err(e) => {
                clog!("do_parse: ERREUR — {}", e);
                self.screen = Screen::Error {
                    message: format!("Erreur lors de la lecture des fichiers:\n\n{}", e),
                };
            }
        }
    }

    // ── Mapping des comptes ───────────────────────────────────────────────────
    fn handle_account_mapping(&mut self, key: KeyEvent) {
        // Lire les valeurs courantes sans borrow prolongé
        let (selected, _) = match &self.screen {
            Screen::AccountMapping { selected, role_idx } => (*selected, *role_idx),
            _ => return,
        };
        let n_accounts = self.accounts.len();
        let n_roles = AccountRole::ALL.len();

        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if selected > 0 {
                    let new_sel = selected - 1;
                    let ri = role_idx_of(self.accounts[new_sel].role);
                    self.screen = Screen::AccountMapping { selected: new_sel, role_idx: ri };
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if selected + 1 < n_accounts {
                    let new_sel = selected + 1;
                    let ri = role_idx_of(self.accounts[new_sel].role);
                    self.screen = Screen::AccountMapping { selected: new_sel, role_idx: ri };
                }
            }
            KeyCode::Left | KeyCode::Char('h') => {
                // Toujours dériver ri du rôle réel du compte (pas de désynchronisation)
                let ri = role_idx_of(self.accounts[selected].role);
                let new_ri = ri.saturating_sub(1);
                self.accounts[selected].role = AccountRole::ALL[new_ri];
                clog!("compte {} → rôle {}", self.accounts[selected].id, AccountRole::ALL[new_ri].label());
                self.screen = Screen::AccountMapping { selected, role_idx: new_ri };
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let ri = role_idx_of(self.accounts[selected].role);
                let new_ri = (ri + 1).min(n_roles - 1);
                self.accounts[selected].role = AccountRole::ALL[new_ri];
                clog!("compte {} → rôle {}", self.accounts[selected].id, AccountRole::ALL[new_ri].label());
                self.screen = Screen::AccountMapping { selected, role_idx: new_ri };
                        }
            KeyCode::Enter => {
                // Vérifier qu'il y a au moins un compte "Opérations"
                let has_ops = self.accounts.iter().any(|a| a.role == AccountRole::Operations);
                if has_ops {
                    self.start_categorizing();
                } else {
                    // Pas de compte opérations défini — forcer le premier
                    self.accounts[0].role = AccountRole::Operations;
                    self.start_categorizing();
                }
            }
            _ => {}
        }
    }

    // ── Démarrer la catégorisation ────────────────────────────────────────────
    fn start_categorizing(&mut self) {
        // Auto-catégoriser les virements inter-comptes avant d'afficher les écrans
        self.auto_categorize_transfers();
        // Calculer les soldes d'ouverture depuis les LEDGERBAL
        self.compute_opening_balances();

        let first_uncategorized = self
            .ops_transactions_indices()
            .into_iter()
            .next();

        if first_uncategorized.is_none() {
            self.enter_fund_balances_step(0);
            return;
        }

        let idx = first_uncategorized.unwrap();
        self.suggestion = self.memory.lookup(&self.transactions[idx].name);
        self.screen = Screen::Categorizing {
            idx,
            step: CategorizingStep::ChooseCategory,
        };
        self.input_buffer.clear();
    }

    /// Pré-remplit l'input_buffer avec la valeur calculée et change d'écran.
    fn enter_fund_balances_step(&mut self, step: u8) {
        let value = match step {
            0 => self.fund_balances.fond_prevoyance_debut,
            1 => self.fund_balances.fond_auto_assurance_debut,
            2 => self.fund_balances.compte_operation_debut,
            _ => 0.0,
        };
        self.input_buffer = if value == 0.0 { String::new() } else { format!("{:.2}", value) };
        self.screen = Screen::FundBalances { step };
    }

    /// Solde d'ouverture = LEDGERBAL − Σ(toutes les transactions du compte).
    /// Fonctionne si le dossier contient tous les relevés depuis l'ouverture jusqu'au téléchargement.
    fn compute_opening_balances(&mut self) {
        for account in &self.accounts {
            if account.role == AccountRole::Ignorer { continue; }
            let txn_sum: f64 = self.transactions.iter()
                .filter(|t| t.account_id == account.id)
                .map(|t| t.amount)
                .sum();
            let opening = ((account.balance - txn_sum) * 100.0).round() / 100.0;
            match account.role {
                AccountRole::Operations        => self.fund_balances.compte_operation_debut    = opening,
                AccountRole::FondsPrevoyance   => self.fund_balances.fond_prevoyance_debut     = opening,
                AccountRole::FondsAutoAssurance => self.fund_balances.fond_auto_assurance_debut = opening,
                AccountRole::Ignorer => {}
            }
        }
        clog!("compute_opening_balances: prévoyance={:.2}, auto-ass={:.2}, opération={:.2}",
            self.fund_balances.fond_prevoyance_debut,
            self.fund_balances.fond_auto_assurance_debut,
            self.fund_balances.compte_operation_debut);
    }

    /// Détecte les virements inter-comptes (même date, même montant absolu, signe opposé)
    /// et les catégorise automatiquement.
    fn auto_categorize_transfers(&mut self) {
        use std::collections::HashMap;
        let mut by_key: HashMap<(chrono::NaiveDate, i64), Vec<usize>> = HashMap::new();

        for i in 0..self.transactions.len() {
            if self.transactions[i].category.is_some() { continue; }
            let t = &self.transactions[i];
            let key = (t.date, (t.amount.abs() * 100.0).round() as i64);
            by_key.entry(key).or_default().push(i);
        }

        for indices in by_key.values() {
            if indices.len() < 2 { continue; }
            for i in 0..indices.len() {
                for j in (i + 1)..indices.len() {
                    let ia = indices[i];
                    let ib = indices[j];
                    let amt_a = self.transactions[ia].amount;
                    let amt_b = self.transactions[ib].amount;
                    let acct_a = self.transactions[ia].account_id.clone();
                    let acct_b = self.transactions[ib].account_id.clone();

                    if acct_a == acct_b { continue; }
                    if (amt_a > 0.0) == (amt_b > 0.0) { continue; }
                    if self.transactions[ia].category.is_some() { continue; }
                    if self.transactions[ib].category.is_some() { continue; }

                    let role_a = self.accounts.iter().find(|a| a.id == acct_a).map(|a| a.role);
                    let role_b = self.accounts.iter().find(|a| a.id == acct_b).map(|a| a.role);

                    let (i_debit, i_credit, r_debit, r_credit) = if amt_a < 0.0 {
                        (ia, ib, role_a, role_b)
                    } else {
                        (ib, ia, role_b, role_a)
                    };

                    let (cat_debit, cat_credit) = match (r_debit, r_credit) {
                        (Some(AccountRole::Operations), Some(AccountRole::FondsPrevoyance)) =>
                            (Some(Category::TransfertFondPrevoyance), Some(Category::Ignorer)),
                        (Some(AccountRole::Operations), Some(AccountRole::FondsAutoAssurance)) =>
                            (Some(Category::TransfertFondAutoAssurance), Some(Category::Ignorer)),
                        (Some(AccountRole::FondsPrevoyance), Some(AccountRole::Operations)) =>
                            (Some(Category::Ignorer), Some(Category::TransfertCompteOperation)),
                        (Some(AccountRole::FondsAutoAssurance), Some(AccountRole::Operations)) =>
                            (Some(Category::UtilisationFondAutoAssurance), Some(Category::TransfertCompteOperation)),
                        (Some(AccountRole::FondsPrevoyance), Some(AccountRole::FondsAutoAssurance)) |
                        (Some(AccountRole::FondsAutoAssurance), Some(AccountRole::FondsPrevoyance)) =>
                            (Some(Category::Ignorer), Some(Category::Ignorer)),
                        _ => (None, None),
                    };

                    if let Some(cat) = cat_debit {
                        clog!("auto_cat: '{}' → {}", self.transactions[i_debit].name, cat.display_label());
                        self.transactions[i_debit].category = Some(cat);
                    }
                    if let Some(cat) = cat_credit {
                        clog!("auto_cat: '{}' → {}", self.transactions[i_credit].name, cat.display_label());
                        self.transactions[i_credit].category = Some(cat);
                    }
                }
            }
        }
    }

    /// Retourne les indices des transactions du compte opérations non ignorées
    fn ops_transactions_indices(&self) -> Vec<usize> {
        let ops_ids: Vec<&str> = self
            .accounts
            .iter()
            .filter(|a| a.role == AccountRole::Operations)
            .map(|a| a.id.as_str())
            .collect();

        self.transactions
            .iter()
            .enumerate()
            .filter(|(_, t)| ops_ids.contains(&t.account_id.as_str()))
            .filter(|(_, t)| t.category.is_none())
            .map(|(i, _)| i)
            .collect()
    }

    // ── Catégorisation ────────────────────────────────────────────────────────
    fn handle_categorizing(&mut self, key: KeyEvent) {
        let (idx, step) = match &self.screen {
            Screen::Categorizing { idx, step } => (*idx, step.clone()),
            _ => return,
        };

        match step {
            CategorizingStep::ChooseCategory => {
                match key.code {
                    // Confirmer la suggestion avec Entrée
                    KeyCode::Enter => {
                        if let Some(cat) = self.suggestion.take() {
                            self.apply_category(idx, cat);
                        }
                    }
                    KeyCode::Char(c) => {
                        let ch = c.to_ascii_uppercase();
                        match ch {
                            '1' => {
                                self.screen = Screen::Categorizing {
                                    idx,
                                    step: CategorizingStep::AskNbLogements,
                                };
                                self.input_buffer.clear();
                            }
                            '2' => self.apply_category(idx, Category::Assurances),
                            '3' => self.apply_category(idx, Category::FraisSyndicatHorizontal),
                            '4' => self.apply_category(idx, Category::Interets),
                            '5' => self.apply_category(idx, Category::Travaux),
                            '6' => self.apply_category(idx, Category::TransfertFondPrevoyance),
                            '7' => self.apply_category(idx, Category::TransfertFondAutoAssurance),
                            '8' => self.apply_category(idx, Category::TransfertCompteOperation),
                            '9' => self.apply_category(idx, Category::UtilisationFondAutoAssurance),
                            '0' => self.apply_category(idx, Category::FraisBancaires),
                            'F' => self.apply_category(idx, Category::FraisAdministratifs),
                            'A' => {
                                self.screen = Screen::Categorizing {
                                    idx,
                                    step: CategorizingStep::AskMembre,
                                };
                                self.input_buffer.clear();
                            }
                            'R' => self.apply_category(idx, Category::AutreRevenu),
                            'I' => self.apply_category(idx, Category::Ignorer),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }

            CategorizingStep::AskNbLogements => match key.code {
                KeyCode::Enter => {
                    if let Ok(nb) = self.input_buffer.trim().parse::<u32>() {
                        if nb > 0 {
                            self.screen = Screen::Categorizing {
                                idx,
                                step: CategorizingStep::AskGroupe { nb },
                            };
                            self.input_buffer.clear();
                        }
                    }
                }
                KeyCode::Char(c) if c.is_ascii_digit() => self.input_buffer.push(c),
                KeyCode::Backspace => { self.input_buffer.pop(); }
                KeyCode::Esc => {
                    self.screen = Screen::Categorizing {
                        idx,
                        step: CategorizingStep::ChooseCategory,
                    };
                    self.input_buffer.clear();
                }
                _ => {}
            },

            CategorizingStep::AskGroupe { nb } => match key.code {
                KeyCode::Char('o') | KeyCode::Char('O') | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.apply_category(
                        idx,
                        Category::FraisCondo {
                            nb_logements: nb,
                            is_groupe: true,
                        },
                    );
                }
                KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.apply_category(
                        idx,
                        Category::FraisCondo {
                            nb_logements: nb,
                            is_groupe: false,
                        },
                    );
                }
                KeyCode::Esc => {
                    self.screen = Screen::Categorizing {
                        idx,
                        step: CategorizingStep::AskNbLogements,
                    };
                    self.input_buffer.clear();
                }
                _ => {}
            },

            CategorizingStep::AskMembre => match key.code {
                KeyCode::Enter => {
                    let membre = self.input_buffer.trim().to_string();
                    if !membre.is_empty() {
                        self.apply_category(
                            idx,
                            Category::RemboursementMembre { membre },
                        );
                    }
                }
                KeyCode::Char(c) => self.input_buffer.push(c),
                KeyCode::Backspace => { self.input_buffer.pop(); }
                KeyCode::Esc => {
                    self.screen = Screen::Categorizing {
                        idx,
                        step: CategorizingStep::ChooseCategory,
                    };
                    self.input_buffer.clear();
                }
                _ => {}
            },
        }
    }

    fn apply_category(&mut self, idx: usize, category: Category) {
        // Mémoriser le choix
        let name = self.transactions[idx].name.clone();
        self.memory.remember(&name, &category);
        let _ = self.memory.save(&self.memory_path);

        self.transactions[idx].category = Some(category);

        // Passer à la transaction suivante non catégorisée
        let remaining = self.ops_transactions_indices();
        if let Some(next_idx) = remaining.into_iter().next() {
            self.suggestion = self.memory.lookup(&self.transactions[next_idx].name);
            self.screen = Screen::Categorizing {
                idx: next_idx,
                step: CategorizingStep::ChooseCategory,
            };
        } else {
            // Toutes les transactions sont catégorisées
            clog!("apply_category: toutes catégorisées → FundBalances step 0");
            self.enter_fund_balances_step(0);
        }
        self.input_buffer.clear();
    }

    // ── Balances des fonds ────────────────────────────────────────────────────
    fn handle_fund_balances(&mut self, key: KeyEvent) {
        let step = match &self.screen {
            Screen::FundBalances { step } => *step,
            _ => return,
        };

        match key.code {
            KeyCode::Enter => {
                let amount: f64 = self
                    .input_buffer
                    .trim()
                    .replace(',', ".")
                    .parse()
                    .unwrap_or(0.0);

                if step == 0 {
                    clog!("fund_balances: prévoyance début = {:.2}", amount);
                    self.fund_balances.fond_prevoyance_debut = amount;
                    self.enter_fund_balances_step(1);
                } else if step == 1 {
                    clog!("fund_balances: auto-assurance début = {:.2}", amount);
                    self.fund_balances.fond_auto_assurance_debut = amount;
                    self.enter_fund_balances_step(2);
                } else {
                    clog!("fund_balances: compte opération début = {:.2}", amount);
                    self.fund_balances.compte_operation_debut = amount;
                    self.screen = Screen::ForecastPrompt;
                    self.input_buffer.clear();
                    clog!("fund_balances: → ForecastPrompt");
                }
            }
            KeyCode::Char(c) if c.is_ascii_digit() || c == '.' || c == ',' => {
                self.input_buffer.push(c);
            }
            KeyCode::Backspace => { self.input_buffer.pop(); }
            _ => {}
        }
    }

    // ── Prévisionnel — invitation ─────────────────────────────────────────────
    fn handle_forecast_prompt(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('o') | KeyCode::Char('O') | KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.forecast_partial = ForecastData::default();
                // Pré-remplir le nb de logements depuis les transactions existantes
                self.forecast_partial.nb_logements = self.detect_nb_logements();
                self.screen = Screen::ForecastInput {
                    step: ForecastStep::Inflation,
                };
                self.input_buffer.clear();
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Enter | KeyCode::Esc => {
                self.forecast = None;
                self.generate_excel();
            }
            _ => {}
        }
    }

    // ── Prévisionnel — saisie ─────────────────────────────────────────────────
    fn handle_forecast_input(&mut self, key: KeyEvent) {
        let step = match &self.screen {
            Screen::ForecastInput { step } => step.clone(),
            _ => return,
        };

        match step {
            ForecastStep::Inflation => self.handle_numeric_input(key, |app, val| {
                app.forecast_partial.inflation_pct = val;
                app.screen = Screen::ForecastInput { step: ForecastStep::CondoFee };
            }),

            ForecastStep::CondoFee => self.handle_numeric_input(key, |app, val| {
                app.forecast_partial.new_condo_fee_per_unit = val;
                app.screen = Screen::ForecastInput { step: ForecastStep::TargetPrevoyance };
            }),

            ForecastStep::TargetPrevoyance => self.handle_numeric_input(key, |app, val| {
                app.forecast_partial.target_fond_prevoyance = val;
                app.screen = Screen::ForecastInput { step: ForecastStep::ExpenseDesc };
            }),

            ForecastStep::ExpenseDesc => match key.code {
                KeyCode::Enter => {
                    let desc = self.input_buffer.trim().to_string();
                    if desc.is_empty() {
                        // Terminer les dépenses
                        let forecast = self.forecast_partial.clone();
                        self.forecast = Some(forecast);
                        self.generate_excel();
                    } else {
                        self.screen = Screen::ForecastInput {
                            step: ForecastStep::ExpenseAmount { desc },
                        };
                        self.input_buffer.clear();
                    }
                }
                KeyCode::Char(c) => self.input_buffer.push(c),
                KeyCode::Backspace => { self.input_buffer.pop(); }
                _ => {}
            },

            ForecastStep::ExpenseAmount { ref desc } => {
                let d = desc.clone();
                self.handle_numeric_input(key, move |app, val| {
                    app.forecast_partial.planned_expenses.push(PlannedExpense {
                        description: d.clone(),
                        amount: val,
                    });
                    app.screen = Screen::ForecastInput { step: ForecastStep::ExpenseDesc };
                });
            }
        }
    }

    fn handle_numeric_input<F>(&mut self, key: KeyEvent, on_confirm: F)
    where
        F: FnOnce(&mut App, f64),
    {
        match key.code {
            KeyCode::Enter => {
                let val: f64 = self
                    .input_buffer
                    .trim()
                    .replace(',', ".")
                    .parse()
                    .unwrap_or(0.0);
                self.input_buffer.clear();
                on_confirm(self, val);
            }
            KeyCode::Char(c) if c.is_ascii_digit() || c == '.' || c == ',' => {
                self.input_buffer.push(c);
            }
            KeyCode::Backspace => { self.input_buffer.pop(); }
            _ => {}
        }
    }

    // ── Génération Excel ──────────────────────────────────────────────────────
    fn generate_excel(&mut self) {
        self.screen = Screen::Generating;
    }

    /// Appelé depuis main.rs une fois que l'écran Generating est affiché
    pub fn do_generate_excel(&mut self) {
        let folder = match &self.folder_path {
            Some(p) => p.clone(),
            None => {
                self.screen = Screen::Error {
                    message: "Aucun dossier sélectionné.".into(),
                };
                return;
            }
        };

        let output_path = folder.join(format!("rapport_syndicat_{}.xlsx", self.year));

        let data = crate::excel::ReportData {
            transactions: &self.transactions,
            accounts: &self.accounts,
            fund_balances: &self.fund_balances,
            forecast: self.forecast.as_ref(),
            year: self.year,
            year_end: self.period_end.year(),
            period_start: self.period_start,
            period_end: self.period_end,
            syndicat_name: &self.syndicat_name,
        };

        match crate::excel::generate_report(&data, &output_path) {
            Ok(()) => {
                self.screen = Screen::Done {
                    output_path: output_path.display().to_string(),
                };
            }
            Err(e) => {
                self.screen = Screen::Error {
                    message: format!("Erreur lors de la génération du rapport:\n\n{}", e),
                };
            }
        }
    }

    // ── Utilitaires ───────────────────────────────────────────────────────────

    /// Compter les transactions opérations catégorisées et totales
    pub fn categorization_progress(&self) -> (usize, usize) {
        let ops_ids: Vec<&str> = self
            .accounts
            .iter()
            .filter(|a| a.role == AccountRole::Operations)
            .map(|a| a.id.as_str())
            .collect();

        let total: usize = self
            .transactions
            .iter()
            .filter(|t| ops_ids.contains(&t.account_id.as_str()))
            .count();

        let done: usize = self
            .transactions
            .iter()
            .filter(|t| ops_ids.contains(&t.account_id.as_str()) && t.category.is_some())
            .count();

        (done, total)
    }

    fn detect_nb_logements(&self) -> u32 {
        // Chercher dans les transactions déjà catégorisées comme FraisCondo
        for txn in &self.transactions {
            if let Some(Category::FraisCondo { nb_logements, .. }) = &txn.category {
                return *nb_logements;
            }
        }
        0
    }
}

/// Retourne l'index de `role` dans `AccountRole::ALL`.
fn role_idx_of(role: AccountRole) -> usize {
    AccountRole::ALL.iter().position(|r| *r == role).unwrap_or(0)
}

/// Nom français du mois (1=janvier … 12=décembre).
pub fn french_month_name(month: u32) -> &'static str {
    match month {
        1 => "janvier", 2 => "février", 3 => "mars", 4 => "avril",
        5 => "mai", 6 => "juin", 7 => "juillet", 8 => "août",
        9 => "septembre", 10 => "octobre", 11 => "novembre", 12 => "décembre",
        _ => "?",
    }
}

