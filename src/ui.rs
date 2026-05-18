use chrono::Datelike;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};

use crate::app::{App, CategorizingStep, ForecastStep, Screen};
use crate::models::CATEGORY_LIST;

const BLEU: Color = Color::Blue; //Rgb(31, 78, 121);
const BLEU_CLAIR: Color = Color::LightBlue; //Rgb(189, 215, 238);
const VERT: Color = Color::Green; //Rgb(55, 86, 35);
const ROUGE: Color = Color::Red; //Rgb(192, 0, 0);
const GRIS: Color = Color::DarkGray; //Rgb(200, 200, 200);
const JAUNE: Color = Color::Yellow; //Rgb(255, 200, 0);

pub fn render(f: &mut Frame, app: &App) {
    let area = f.area();

    // Fond global
    f.render_widget(Block::default().style(Style::default().bg(Color::White)), area);

    // Layout: barre de titre + contenu + aide
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // titre
            Constraint::Min(5),     // contenu
            Constraint::Length(3),  // aide
        ])
        .split(area);

    render_title_bar(f, layout[0], app);

    match &app.screen {
        Screen::Welcome => render_welcome(f, layout[1], layout[2]),
        Screen::FolderPicker => render_folder_picker(f, layout[1], layout[2], app),
        Screen::YearStart => render_year_start(f, layout[1], layout[2], app),
        Screen::Parsing { message } => render_parsing(f, layout[1], message),
        Screen::AccountMapping { selected, role_idx } => {
            render_account_mapping(f, layout[1], layout[2], app, *selected, *role_idx)
        }
        Screen::Categorizing { idx, step } => {
            render_categorizing(f, layout[1], layout[2], app, *idx, step)
        }
        Screen::FundBalances { step } => render_fund_balances(f, layout[1], layout[2], app, *step),
        Screen::ForecastPrompt => render_forecast_prompt(f, layout[1], layout[2], app),
        Screen::ForecastInput { step } => render_forecast_input(f, layout[1], layout[2], app, step),
        Screen::Generating => render_generating(f, layout[1]),
        Screen::Done { output_path } => render_done(f, layout[1], layout[2], output_path),
        Screen::Error { message } => render_error(f, layout[1], layout[2], message),
    }
}

// ─── Barre de titre ──────────────────────────────────────────────────────────
fn render_title_bar(f: &mut Frame, area: Rect, app: &App) {
    let (done, total) = app.categorization_progress();
    let progress_text = if total > 0 {
        format!("  [{}/{}]", done, total)
    } else {
        String::new()
    };

    let title = Line::from(vec![
        Span::styled("  COPRO-COMPTES ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        Span::styled("— Syndicat de copropriété", Style::default().fg(BLEU_CLAIR)),
        Span::styled(progress_text, Style::default().fg(JAUNE).add_modifier(Modifier::BOLD)),
    ]);

    let block = Block::default()
        .style(Style::default().bg(BLEU))
        .borders(Borders::NONE);

    let para = Paragraph::new(title)
        .block(block)
        .alignment(Alignment::Left);

    f.render_widget(para, area);
}

// ─── Welcome ──────────────────────────────────────────────────────────────────
fn render_welcome(f: &mut Frame, area: Rect, help_area: Rect) {
    let block = styled_block("Bienvenue");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            "  OUTIL DE GESTION COMPTABLE ANNUELLE",
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "  Syndicat de copropriété — Québec",
            Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
        )),
        Line::from(""),
        Line::from(Span::styled("  Cet outil vous permettra de:", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(Span::styled("    ✓  Lire vos relevés bancaires au format OFX", Style::default().fg(GRIS))),
        Line::from(Span::styled("    ✓  Catégoriser chaque transaction", Style::default().fg(GRIS))),
        Line::from(Span::styled("    ✓  Produire le rapport annuel en format Excel", Style::default().fg(GRIS))),
        Line::from(Span::styled("    ✓  Faire un prévisionnel pour l'année suivante", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(""),
        Line::from(Span::styled(
            "  PRÉPARATION: Téléchargez vos 12 relevés mensuels au format OFX",
            Style::default().fg(ROUGE).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled("  depuis le site de votre institution financière, et placez-les", Style::default().fg(GRIS))),
        Line::from(Span::styled("  tous dans un même dossier sur votre ordinateur.", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(""),
        Line::from(Span::styled(
            "  ▶  Appuyez sur ENTRÉE pour commencer",
            Style::default().fg(VERT).add_modifier(Modifier::BOLD),
        )),
    ]);

    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
    render_help_bar(f, help_area, &[("Entrée", "Commencer"), ("Ctrl+Q", "Quitter")]);
}

// ─── Sélection du dossier ────────────────────────────────────────────────────
fn render_folder_picker(f: &mut Frame, area: Rect, help_area: Rect, app: &App) {
    let block = styled_block("Étape 1 — Sélection du dossier OFX");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled("  Indiquez le dossier contenant vos fichiers OFX (.ofx ou .qfx):", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(Span::styled(
            "  Appuyez sur F (ou ENTRÉE si vide) pour ouvrir l'explorateur de fichiers.",
            Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
        )),
        Line::from(Span::styled("  Ou tapez le chemin ci-dessous:", Style::default().fg(GRIS))),
        Line::from(""),
    ]);

    let input_display = format!("  > {}█", app.input_buffer);
    let mut lines = text.lines.clone();
    lines.push(Line::from(Span::styled(
        input_display,
        Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
    )));

    f.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }),
        inner,
    );

    render_help_bar(
        f,
        help_area,
        &[("F / Entrée vide", "Explorateur"), ("Entrée", "Confirmer chemin"), ("Échap", "Retour")],
    );
}

// ─── Mois de début d'exercice ────────────────────────────────────────────────
fn render_year_start(f: &mut Frame, area: Rect, help_area: Rect, app: &App) {
    use crate::app::french_month_name;

    let block = styled_block("Étape 2 — Exercice financier");
    let inner = block.inner(area);
    f.render_widget(block, area);

    // Aperçu du mois choisi
    let month_preview: u32 = app.input_buffer.trim().parse().unwrap_or(0);
    let preview_label = if (1..=12).contains(&month_preview) {
        format!("  → Exercice débutant en {}", french_month_name(month_preview))
    } else {
        "  → (entrez un numéro entre 1 et 12)".to_string()
    };

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Quel est le premier mois de l'exercice financier du syndicat?",
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("    1 = janvier   4 = avril    7 = juillet   10 = octobre", Style::default().fg(GRIS))),
        Line::from(Span::styled("    2 = février   5 = mai      8 = août      11 = novembre", Style::default().fg(GRIS))),
        Line::from(Span::styled("    3 = mars      6 = juin     9 = septembre 12 = décembre", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(Span::styled(
            "  Pour la plupart des syndicats québécois: 1 (janvier)",
            Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("  Mois (1-12): > {}█", app.input_buffer),
            Style::default().fg(VERT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            preview_label,
            Style::default().fg(BLEU).add_modifier(Modifier::ITALIC),
        )),
    ];
    let _ = lines;

    f.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }),
        inner,
    );
    render_help_bar(f, help_area, &[("1-12", "Numéro du mois"), ("Entrée", "Confirmer"), ("Échap", "Retour")]);
}

// ─── Analyse en cours ────────────────────────────────────────────────────────
fn render_parsing(f: &mut Frame, area: Rect, message: &str) {
    let block = styled_block("Lecture des fichiers...");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            "  ⏳ Analyse des fichiers OFX en cours...",
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(format!("  {}", message), Style::default().fg(GRIS))),
    ]);

    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
}

// ─── Mapping des comptes ─────────────────────────────────────────────────────
fn render_account_mapping(
    f: &mut Frame,
    area: Rect,
    help_area: Rect,
    app: &App,
    selected: usize,
    _role_idx: usize,
) {
    let block = styled_block("Étape 2 — Identification des comptes");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines: Vec<Line> = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Nous avons trouvé les comptes suivants. Veuillez indiquer le rôle de chacun:",
            Style::default().fg(GRIS),
        )),
        Line::from(""),
    ];

    for (i, account) in app.accounts.iter().enumerate() {
        let is_selected = i == selected;
        let prefix = if is_selected { " ▶ " } else { "   " };
        let style_acc = if is_selected {
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(GRIS)
        };
        let style_role = if is_selected {
            Style::default().fg(VERT).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(GRIS)
        };

        lines.push(Line::from(vec![
            Span::styled(
                format!(
                    "{}Compte {}: {} ({})  Solde: {:.2} $",
                    prefix,
                    i + 1,
                    account.id,
                    account.account_type,
                    account.balance
                ),
                style_acc,
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("     → Ce compte est : ", Style::default().fg(GRIS)),
            Span::styled(
                format!("[ {} ]", account.role.label()),
                style_role,
            ),
        ]));
        lines.push(Line::from(""));
    }

    if selected < app.accounts.len() {
        lines.push(Line::from(Span::styled(
            "  ← → pour changer le rôle du compte sélectionné",
            Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
        )));
    }

    f.render_widget(Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }), inner);

    render_help_bar(
        f,
        help_area,
        &[
            ("↑↓", "Changer de compte"),
            ("←→", "Changer le rôle"),
            ("Entrée", "Confirmer"),
        ],
    );
}

// ─── Catégorisation ───────────────────────────────────────────────────────────
fn render_categorizing(
    f: &mut Frame,
    area: Rect,
    help_area: Rect,
    app: &App,
    idx: usize,
    step: &CategorizingStep,
) {
    let txn = &app.transactions[idx];
    let (done, total) = app.categorization_progress();

    // Layout: info transaction en haut, liste des catégories en bas
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(4)])
        .split(area);

    // ── Boîte transaction ────────────────────────────────────────────────────
    let sign_color = if txn.amount >= 0.0 { VERT } else { ROUGE };
    let amount_label = if txn.amount >= 0.0 {
        format!("+ {:.2} $", txn.amount)
    } else {
        format!("  {:.2} $", txn.amount)
    };

    let block = Block::default()
        .title(format!(" Transaction {}/{} ", done + 1, total))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BLEU));
    let inner = block.inner(layout[0]);
    f.render_widget(block, layout[0]);

    let mut txn_lines = vec![
        Line::from(vec![
            Span::styled("  Date    : ", Style::default().fg(GRIS)),
            Span::styled(
                txn.date.format("%d %B %Y").to_string(),
                Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Montant : ", Style::default().fg(GRIS)),
            Span::styled(amount_label, Style::default().fg(sign_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  Libellé : ", Style::default().fg(GRIS)),
            Span::styled(
                if txn.name.is_empty() { txn.memo.as_str() } else { txn.name.as_str() },
                Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
            ),
        ]),
    ];
    if !txn.memo.is_empty() && !txn.name.is_empty() {
        txn_lines.push(Line::from(vec![
            Span::styled("  Mémo    : ", Style::default().fg(GRIS)),
            Span::styled(&txn.memo, Style::default().fg(GRIS)),
        ]));
    }

    // Suggestion mémorisée
    if let Some(ref cat) = app.suggestion {
        txn_lines.push(Line::from(""));
        txn_lines.push(Line::from(vec![
            Span::styled("  💡 Suggestion : ", Style::default().fg(JAUNE).add_modifier(Modifier::BOLD)),
            Span::styled(cat.display_label(), Style::default().fg(VERT).add_modifier(Modifier::BOLD)),
            Span::styled("  (ENTRÉE pour confirmer)", Style::default().fg(GRIS)),
        ]));
    }

    f.render_widget(
        Paragraph::new(Text::from(txn_lines)).wrap(Wrap { trim: false }),
        inner,
    );

    // ── Sous-prompt ou liste de catégories ────────────────────────────────────
    match step {
        CategorizingStep::ChooseCategory => {
            render_category_list(f, layout[1]);
            render_help_bar(
                f,
                help_area,
                &[("0-9/F/A/R/I", "Choisir catégorie"), ("Entrée", "Confirmer suggestion"), ("Ctrl+Q", "Quitter")],
            );
        }
        CategorizingStep::AskNbLogements => {
            render_sub_input(
                f,
                layout[1],
                "Nombre de logements dans l'immeuble (ex: 4)",
                &app.input_buffer,
            );
            render_help_bar(f, help_area, &[("Chiffres", "Saisir"), ("Entrée", "Valider"), ("Échap", "Retour")]);
        }
        CategorizingStep::AskGroupe { nb } => {
            render_sub_prompt(
                f,
                layout[1],
                &format!(
                    "Ce paiement de frais de condo ({} logements) est-il GROUPÉ\n\
                     (un seul paiement pour plusieurs logements) ?",
                    nb
                ),
                "[O]ui  —  Paiement groupé (un seul versement pour tous)",
                "[N]on  —  Paiement unitaire (un paiement par logement)",
            );
            render_help_bar(f, help_area, &[("O", "Groupé"), ("N", "Unitaire"), ("Échap", "Retour")]);
        }
        CategorizingStep::AskMembre => {
            render_sub_input(
                f,
                layout[1],
                "Nom du membre (copropriétaire) remboursé:",
                &app.input_buffer,
            );
            render_help_bar(f, help_area, &[("Texte", "Saisir le nom"), ("Entrée", "Valider"), ("Échap", "Retour")]);
        }
    }
}

fn render_category_list(f: &mut Frame, area: Rect) {
    let block = styled_block("Choisissez une catégorie");
    let inner = block.inner(area);
    f.render_widget(block, area);

    // Deux colonnes de catégories
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner);

    let half = CATEGORY_LIST.len() / 2 + CATEGORY_LIST.len() % 2;
    let left_cats = &CATEGORY_LIST[..half.min(CATEGORY_LIST.len())];
    let right_cats = if half < CATEGORY_LIST.len() {
        &CATEGORY_LIST[half..]
    } else {
        &[]
    };

    let left_lines: Vec<Line> = left_cats
        .iter()
        .map(|(k, label)| {
            Line::from(vec![
                Span::styled(
                    format!("  [{}] ", k),
                    Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
                ),
                Span::styled(*label, Style::default().fg(GRIS)),
            ])
        })
        .collect();

    let right_lines: Vec<Line> = right_cats
        .iter()
        .map(|(k, label)| {
            Line::from(vec![
                Span::styled(
                    format!("  [{}] ", k),
                    Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
                ),
                Span::styled(*label, Style::default().fg(GRIS)),
            ])
        })
        .collect();

    f.render_widget(Paragraph::new(Text::from(left_lines)), cols[0]);
    f.render_widget(Paragraph::new(Text::from(right_lines)), cols[1]);
}

fn render_sub_input(f: &mut Frame, area: Rect, prompt: &str, buffer: &str) {
    let block = styled_block("");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("  {}", prompt),
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("  > {}█", buffer),
            Style::default().fg(VERT).add_modifier(Modifier::BOLD),
        )),
    ]);
    f.render_widget(Paragraph::new(text), inner);
}

fn render_sub_prompt(f: &mut Frame, area: Rect, question: &str, opt1: &str, opt2: &str) {
    let block = styled_block("");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let _lines = vec![Line::from(""), Line::from(Span::styled(
        format!("  {}", question.replace('\n', "\n  ")),
        Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
    )), Line::from("")];

    for _line in question.lines() {
        // Already included above, skip - just use the formatted version
    }
    let _lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Question:",
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
    ];
    let mut all_lines = vec![Line::from("")];
    for (i, l) in question.lines().enumerate() {
        let style = if i == 0 {
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(GRIS)
        };
        all_lines.push(Line::from(Span::styled(format!("  {}", l), style)));
    }
    all_lines.push(Line::from(""));
    all_lines.push(Line::from(Span::styled(
        format!("  {}", opt1),
        Style::default().fg(VERT).add_modifier(Modifier::BOLD),
    )));
    all_lines.push(Line::from(Span::styled(
        format!("  {}", opt2),
        Style::default().fg(ROUGE).add_modifier(Modifier::BOLD),
    )));

    f.render_widget(Paragraph::new(Text::from(all_lines)).wrap(Wrap { trim: false }), inner);
}

// ─── Balances des fonds ───────────────────────────────────────────────────────
fn render_fund_balances(f: &mut Frame, area: Rect, help_area: Rect, app: &App, step: u8) {
    let period_label = format!(
        "1er {} {}",
        french_month(app.period_start.month()),
        app.period_start.year()
    );

    let (title, prompt) = if step == 0 {
        (
            "Étape 4 — Fond de prévoyance",
            format!(
                "Quel était le solde du fond de prévoyance au {} ?\n\
                 (Entrez 0 si inexistant ou inconnu)",
                period_label
            ),
        )
    } else if step == 1 {
        (
            "Étape 4 — Fond d'auto-assurance",
            format!(
                "Quel était le solde du fond d'auto-assurance au {} ?\n\
                 (Entrez 0 si inexistant ou non applicable)",
                period_label
            ),
        )
    } else {
        (
            "Étape 4 — Compte d'opération",
            format!(
                "Quel était le solde du compte d'opération au {} ?\n\
                 (Entrez 0 si inconnu)",
                period_label
            ),
        )
    };

    let block = styled_block(title);
    let inner = block.inner(area);
    f.render_widget(block, area);

    // Indique si la valeur a été calculée automatiquement (input_buffer non vide au chargement)
    let is_auto = !app.input_buffer.is_empty();
    let auto_hint = if is_auto {
        "  ✓ Calculé automatiquement depuis les relevés. Modifiez si nécessaire."
    } else {
        ""
    };

    let mut lines = vec![Line::from("")];
    for l in prompt.lines() {
        lines.push(Line::from(Span::styled(
            format!("  {}", l),
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(""));
    if is_auto {
        lines.push(Line::from(Span::styled(
            auto_hint,
            Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
        )));
        lines.push(Line::from(""));
    }
    lines.push(Line::from(Span::styled(
        format!("  Montant ($): > {}█", app.input_buffer),
        Style::default().fg(VERT).add_modifier(Modifier::BOLD),
    )));

    f.render_widget(Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }), inner);
    render_help_bar(f, help_area, &[("Chiffres", "Saisir montant"), ("Entrée", "Valider"), ("Effacer", "Corriger")]);
}

// ─── Prévisionnel — invitation ────────────────────────────────────────────────
fn render_forecast_prompt(f: &mut Frame, area: Rect, help_area: Rect, _app: &App) {
    let block = styled_block("Étape 5 — Prévisionnel (facultatif)");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Voulez-vous produire un budget prévisionnel pour l'année suivante ?",
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("  Cela vous permettra de:", Style::default().fg(GRIS))),
        Line::from(Span::styled("    - Estimer les charges de l'an prochain (avec inflation)", Style::default().fg(GRIS))),
        Line::from(Span::styled("    - Planifier des dépenses exceptionnelles", Style::default().fg(GRIS))),
        Line::from(Span::styled("    - Calculer les frais de condo recommandés", Style::default().fg(GRIS))),
        Line::from(Span::styled("    - Vérifier si le fond de prévoyance atteindra votre cible", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(""),
        Line::from(vec![
            Span::styled("  [O]", Style::default().fg(VERT).add_modifier(Modifier::BOLD)),
            Span::styled("ui — Produire le prévisionnel", Style::default().fg(GRIS)),
        ]),
        Line::from(vec![
            Span::styled("  [N]", Style::default().fg(ROUGE).add_modifier(Modifier::BOLD)),
            Span::styled("on — Générer le rapport maintenant", Style::default().fg(GRIS)),
        ]),
    ]);

    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
    render_help_bar(f, help_area, &[("O", "Oui, faire le prévisionnel"), ("N / Entrée", "Non, générer le rapport")]);
}

// ─── Prévisionnel — saisie ────────────────────────────────────────────────────
fn render_forecast_input(f: &mut Frame, area: Rect, help_area: Rect, app: &App, step: &ForecastStep) {
    let (title, prompt, hint) = match step {
        ForecastStep::Inflation => (
            "Prévisionnel — Inflation",
            format!("Quel taux d'inflation estimez-vous pour {} ?\n(en %, ex: 3.5 pour 3.5%)", app.year + 1),
            "Ce taux sera appliqué à toutes les charges récurrentes.",
        ),
        ForecastStep::CondoFee => (
            "Prévisionnel — Frais de condo",
            format!(
                "Nouveau montant mensuel des frais de condo PAR LOGEMENT pour {} ?\n\
                 (ex: 250.00 — entrez 0 pour conserver le même montant)",
                app.year + 1
            ),
            "Laissez 0 pour utiliser le même montant que cette année.",
        ),
        ForecastStep::TargetPrevoyance => (
            "Prévisionnel — Fond de prévoyance",
            format!(
                "Quel est le montant CIBLE du fond de prévoyance pour {} ?\n\
                 (entrez 0 si pas d'objectif particulier)",
                app.year + 1
            ),
            "La loi 16 exige un fond de prévoyance d'au moins 5% du budget annuel.",
        ),
        ForecastStep::ExpenseDesc => (
            "Prévisionnel — Dépenses exceptionnelles",
            "Description de la dépense planifiée:\n\
             (laissez vide et appuyez sur ENTRÉE pour terminer)".to_string(),
            "Ex: Réfection du toit, Remplacement des fenêtres...",
        ),
        ForecastStep::ExpenseAmount { desc } => (
            "Prévisionnel — Dépenses exceptionnelles",
            format!("Montant estimé pour: {}", desc),
            "Entrez le montant en dollars.",
        ),
    };

    let block = styled_block(title);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines = vec![Line::from("")];
    for l in prompt.lines() {
        lines.push(Line::from(Span::styled(
            format!("  {}", l),
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", hint),
        Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  > {}█", app.input_buffer),
        Style::default().fg(VERT).add_modifier(Modifier::BOLD),
    )));

    // Montrer les dépenses déjà saisies
    if !app.forecast_partial.planned_expenses.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "  Dépenses déjà saisies:",
            Style::default().fg(GRIS),
        )));
        for exp in &app.forecast_partial.planned_expenses {
            lines.push(Line::from(Span::styled(
                format!("    - {} : {:.2} $", exp.description, exp.amount),
                Style::default().fg(GRIS),
            )));
        }
    }

    f.render_widget(Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }), inner);
    render_help_bar(f, help_area, &[("Texte/chiffres", "Saisir"), ("Entrée", "Valider / Terminer si vide")]);
}

// ─── Génération en cours ──────────────────────────────────────────────────────
fn render_generating(f: &mut Frame, area: Rect) {
    let block = styled_block("Génération du rapport Excel...");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            "  ⏳ Création du fichier Excel en cours...",
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("  Veuillez patienter.", Style::default().fg(GRIS))),
    ]);
    f.render_widget(Paragraph::new(text), inner);
}

// ─── Terminé ──────────────────────────────────────────────────────────────────
fn render_done(f: &mut Frame, area: Rect, help_area: Rect, output_path: &str) {
    let block = styled_block("✓ Rapport généré avec succès !");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let text = Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Le rapport annuel a été généré avec succès.",
            Style::default().fg(VERT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("  Fichier Excel créé:", Style::default().fg(GRIS))),
        Line::from(Span::styled(
            format!("  {}", output_path),
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Le fichier contient les feuilles suivantes:",
            Style::default().fg(GRIS),
        )),
        Line::from(Span::styled("    • Titre", Style::default().fg(GRIS))),
        Line::from(Span::styled("    • État des résultats", Style::default().fg(GRIS))),
        Line::from(Span::styled("    • Fond de prévoyance", Style::default().fg(GRIS))),
        Line::from(Span::styled("    • Fond d'auto-assurance", Style::default().fg(GRIS))),
        Line::from(Span::styled("    • Transactions (détail complet)", Style::default().fg(GRIS))),
        Line::from(Span::styled("    • Prévisionnel (si demandé)", Style::default().fg(GRIS))),
        Line::from(""),
        Line::from(Span::styled(
            "  Merci d'avoir utilisé Copro-Comptes !",
            Style::default().fg(GRIS).add_modifier(Modifier::ITALIC),
        )),
    ]);

    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
    render_help_bar(f, help_area, &[("Q / Entrée", "Quitter")]);
}

// ─── Erreur ───────────────────────────────────────────────────────────────────
fn render_error(f: &mut Frame, area: Rect, help_area: Rect, message: &str) {
    let block = Block::default()
        .title(" ✗ Erreur ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(ROUGE));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines = vec![Line::from(""), Line::from(Span::styled(
        "  Une erreur s'est produite:",
        Style::default().fg(ROUGE).add_modifier(Modifier::BOLD),
    )), Line::from("")];
    for l in message.lines() {
        lines.push(Line::from(Span::styled(
            format!("  {}", l),
            Style::default().fg(Color::DarkGray),
        )));
    }

    f.render_widget(Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }), inner);
    render_help_bar(f, help_area, &[("Q / Entrée", "Quitter")]);
}

// ─── Barre d'aide ─────────────────────────────────────────────────────────────
fn render_help_bar(f: &mut Frame, area: Rect, shortcuts: &[(&str, &str)]) {
    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::styled("  ", Style::default().fg(GRIS)));
    for (i, (key, desc)) in shortcuts.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  |  ", Style::default().fg(GRIS)));
        }
        spans.push(Span::styled(
            format!("[{}]", key),
            Style::default().fg(BLEU).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {}", desc), Style::default().fg(GRIS)));
    }

    let block = Block::default()
        .style(Style::default().bg(Color::Rgb(240, 240, 240)))
        .borders(Borders::TOP)
        .border_style(Style::default().fg(BLEU_CLAIR));

    let para = Paragraph::new(Line::from(spans)).block(block);
    f.render_widget(para, area);
}


fn french_month(month: u32) -> &'static str {
    match month {
        1 => "janvier", 2 => "février", 3 => "mars", 4 => "avril",
        5 => "mai", 6 => "juin", 7 => "juillet", 8 => "août",
        9 => "septembre", 10 => "octobre", 11 => "novembre", 12 => "décembre",
        _ => "?",
    }
}

// ─── Block stylisé ────────────────────────────────────────────────────────────
fn styled_block(title: &str) -> Block<'_> {
    Block::default()
        .title(format!(" {} ", title))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BLEU))
}
