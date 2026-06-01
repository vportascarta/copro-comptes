use anyhow::Result;
use chrono::Datelike;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet};
use std::path::Path;

use crate::models::{AccountInfo, AccountRole, Category, ForecastData, FundBalances, Transaction};

// ─── Couleurs de la charte graphique ────────────────────────────────────────
const BLEU_FONCE: Color = Color::RGB(0x1F4E79);
const BLEU_CLAIR: Color = Color::RGB(0xBDD7EE);
const GRIS_CLAIR: Color = Color::RGB(0xF2F2F2);
#[allow(dead_code)]
const VERT_CLAIR: Color = Color::RGB(0xE2EFDA);
#[allow(dead_code)]
const ROUGE_CLAIR: Color = Color::RGB(0xFFE2E2);

pub struct ReportData<'a> {
    pub transactions: &'a [Transaction],
    pub accounts: &'a [AccountInfo],
    pub fund_balances: &'a FundBalances,
    pub forecast: Option<&'a ForecastData>,
    pub year: i32,
    pub year_end: i32,
    pub period_start: chrono::NaiveDate,
    pub period_end: chrono::NaiveDate,
    pub syndicat_name: &'a str,
}

/// "2025" si même année, "2025-2026" si bi-annuel
fn year_label(data: &ReportData) -> String {
    if data.year_end > data.year {
        format!("{}-{}", data.year, data.year_end)
    } else {
        format!("{}", data.year)
    }
}

fn french_month_xl(month: u32) -> &'static str {
    match month {
        1 => "janvier", 2 => "f\u{e9}vrier", 3 => "mars", 4 => "avril",
        5 => "mai", 6 => "juin", 7 => "juillet", 8 => "ao\u{fb}t",
        9 => "septembre", 10 => "octobre", 11 => "novembre", 12 => "d\u{e9}cembre",
        _ => "?",
    }
}

fn french_date_today() -> String {
    let now = chrono::Local::now();
    format!("{} {} {}", now.day(), french_month_xl(now.month()), now.year())
}

/// "1er juin", "30 avril", etc.
fn french_date_short(date: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let day = date.day();
    let ordinal = if day == 1 { "1er".to_string() } else { day.to_string() };
    format!("{} {}", ordinal, french_month_xl(date.month()))
}

pub fn generate_report(data: &ReportData, output_path: &Path) -> Result<()> {
    let mut workbook = Workbook::new();

    add_title_sheet(&mut workbook, data)?;
    add_results_sheet(&mut workbook, data)?;
    add_prevoyance_sheet(&mut workbook, data)?;
    add_auto_assurance_sheet(&mut workbook, data)?;
    add_transactions_sheet(&mut workbook, data)?;

    if let Some(forecast) = data.forecast {
        add_forecast_sheet(&mut workbook, data, forecast)?;
    }

    workbook.save(output_path)?;
    Ok(())
}

// ─── Feuille 1 : Page titre ──────────────────────────────────────────────────
fn add_title_sheet(wb: &mut Workbook, data: &ReportData) -> Result<()> {
    let ws = wb.add_worksheet();
    ws.set_name("Titre")?;
    ws.set_column_width(0, 60)?;

    let fmt_title = Format::new()
        .set_bold()
        .set_font_size(20.0)
        .set_font_color(BLEU_FONCE)
        .set_align(FormatAlign::Center);

    let fmt_sub = Format::new()
        .set_font_size(14.0)
        .set_font_color(BLEU_FONCE)
        .set_align(FormatAlign::Center);

    let fmt_body = Format::new().set_font_size(12.0).set_align(FormatAlign::Center);

    ws.write_with_format(1, 0, "ÉTATS FINANCIERS ANNUELS", &fmt_title)?;
    ws.write_with_format(3, 0, data.syndicat_name, &fmt_sub)?;
    ws.write_with_format(5, 0, &format!("Exercice financier {}", year_label(data)), &fmt_body)?;
    ws.write_with_format(
        7,
        0,
        &format!("Pr\u{e9}par\u{e9} le: {}", french_date_today()),
        &fmt_body,
    )?;
    ws.write_with_format(
        9,
        0,
        "Produit par l'outil Copro-Comptes — conforme aux exigences du Code civil du Québec",
        &Format::new()
            .set_font_size(10.0)
            .set_italic()
            .set_align(FormatAlign::Center),
    )?;

    Ok(())
}

// ─── Feuille 2 : État des résultats ─────────────────────────────────────────
fn add_results_sheet(wb: &mut Workbook, data: &ReportData) -> Result<()> {
    let ws = wb.add_worksheet();
    ws.set_name("État des résultats")?;
    ws.set_column_width(0, 52)?;
    ws.set_column_width(1, 20)?;

    let _fmt_header = header_fmt();
    let fmt_section = section_fmt();
    let fmt_money = money_fmt();
    let _fmt_money_neg = money_neg_fmt();
    let fmt_total = total_fmt();
    let fmt_total_money = total_money_fmt();
    let fmt_bold = Format::new().set_bold();

    let mut row: u32 = 0;

    // Titre
    ws.merge_range(row, 0, row, 1, "ÉTAT DES RÉSULTATS", &header_fmt())?;
    row += 1;
    ws.merge_range(
        row,
        0,
        row,
        1,
        &if data.year_end > data.year {
            format!("Exercice {} au {}", data.year, data.year_end)
        } else {
            format!("Exercice se terminant le 31 d\u{e9}cembre {}", data.year)
        },
        &Format::new().set_italic().set_align(FormatAlign::Center),
    )?;
    row += 2;

    // Collect les transactions de l'account opérations
    let ops_txns: Vec<&Transaction> = data
        .transactions
        .iter()
        .filter(|t| {
            data.accounts
                .iter()
                .any(|a| a.id == t.account_id && a.role == AccountRole::Operations)
        })
        .filter(|t| !matches!(t.category, Some(Category::Ignorer) | None))
        .collect();

    // ── REVENUS ──────────────────────────────────────────────────────────────
    ws.write_with_format(row, 0, "REVENUS", &fmt_section)?;
    row += 1;

    let frais_condo: f64 = ops_txns
        .iter()
        .filter(|t| matches!(t.category, Some(Category::FraisCondo { .. })))
        .map(|t| t.amount.abs())
        .sum();

    let interets: f64 = ops_txns
        .iter()
        .filter(|t| matches!(t.category, Some(Category::Interets)))
        .map(|t| t.amount.abs())
        .sum();

    // Inclure les intérêts des comptes d'épargne (exclure virements entrants Ignorer)
    let interets_epargne: f64 = data
        .transactions
        .iter()
        .filter(|t| {
            data.accounts.iter().any(|a| {
                a.id == t.account_id
                    && matches!(
                        a.role,
                        AccountRole::FondsPrevoyance | AccountRole::FondsAutoAssurance
                    )
            })
        })
        .filter(|t| t.amount > 0.0 && !matches!(t.category, Some(Category::Ignorer)))
        .map(|t| t.amount)
        .sum();

    let autre_revenu: f64 = ops_txns
        .iter()
        .filter(|t| matches!(t.category, Some(Category::AutreRevenu)))
        .map(|t| t.amount.abs())
        .sum();

    let total_revenus = frais_condo + interets + interets_epargne + autre_revenu;

    write_money_row(ws, row, "  Contributions des copropriétaires (frais de condo)", frais_condo, &fmt_bold, &fmt_money)?;
    row += 1;
    if interets + interets_epargne > 0.0 {
        write_money_row(ws, row, "  Intérêts et revenus de placement", interets + interets_epargne, &fmt_bold, &fmt_money)?;
        row += 1;
    }
    if autre_revenu > 0.0 {
        write_money_row(ws, row, "  Autres revenus", autre_revenu, &fmt_bold, &fmt_money)?;
        row += 1;
    }

    ws.write_with_format(row, 0, "TOTAL DES REVENUS", &fmt_total)?;
    ws.write_number_with_format(row, 1, total_revenus, &fmt_total_money)?;
    row += 2;

    // ── CHARGES ──────────────────────────────────────────────────────────────
    ws.write_with_format(row, 0, "CHARGES", &fmt_section)?;
    row += 1;

    let assurances: f64 = sum_category(&ops_txns, |c| matches!(c, Category::Assurances));
    let syndicat_horiz: f64 = sum_category(&ops_txns, |c| matches!(c, Category::FraisSyndicatHorizontal));
    let travaux: f64 = sum_category(&ops_txns, |c| matches!(c, Category::Travaux));
    let frais_banc: f64 = sum_category(&ops_txns, |c| matches!(c, Category::FraisBancaires));
    let frais_admin: f64 = sum_category(&ops_txns, |c| matches!(c, Category::FraisAdministratifs));
    let remboursements: f64 = sum_category(&ops_txns, |c| matches!(c, Category::RemboursementMembre { .. }));
    let transfert_prev: f64 = sum_category(&ops_txns, |c| matches!(c, Category::TransfertFondPrevoyance));
    let transfert_auto: f64 = sum_category(&ops_txns, |c| matches!(c, Category::TransfertFondAutoAssurance));
    let util_auto: f64 = sum_category(&ops_txns, |c| matches!(c, Category::UtilisationFondAutoAssurance));
    let transfert_oper: f64 = sum_category(&ops_txns, |c| matches!(c, Category::TransfertCompteOperation));

    let total_charges = assurances + syndicat_horiz + travaux + frais_banc + frais_admin + remboursements + util_auto;
    let total_transferts = transfert_prev + transfert_auto + transfert_oper;

    write_money_row_if(ws, &mut row, "  Assurances", assurances, &fmt_bold, &fmt_money)?;
    write_money_row_if(ws, &mut row, "  Frais syndicat horizontal", syndicat_horiz, &fmt_bold, &fmt_money)?;
    write_money_row_if(ws, &mut row, "  Travaux et entretien", travaux, &fmt_bold, &fmt_money)?;
    write_money_row_if(ws, &mut row, "  Frais bancaires", frais_banc, &fmt_bold, &fmt_money)?;
    write_money_row_if(ws, &mut row, "  Frais administratifs", frais_admin, &fmt_bold, &fmt_money)?;
    write_money_row_if(ws, &mut row, "  Remboursements aux membres", remboursements, &fmt_bold, &fmt_money)?;
    write_money_row_if(ws, &mut row, "  Utilisation fond d'auto-assurance", util_auto, &fmt_bold, &fmt_money)?;

    ws.write_with_format(row, 0, "TOTAL DES CHARGES", &fmt_total)?;
    ws.write_number_with_format(row, 1, total_charges, &fmt_total_money)?;
    row += 2;

    // ── EXCÉDENT / DÉFICIT ───────────────────────────────────────────────────
    let excedent = total_revenus - total_charges;
    let fmt_exc = if excedent >= 0.0 {
        Format::new().set_bold().set_font_color(Color::RGB(0x375623))
    } else {
        Format::new().set_bold().set_font_color(Color::RGB(0xC00000))
    };

    ws.write_with_format(row, 0, "EXCÉDENT (DÉFICIT) DE L'EXERCICE", &fmt_exc)?;
    let exc_money = Format::new()
        .set_bold()
        .set_num_format("#,##0.00 $")
        .set_font_color(if excedent >= 0.0 {
            Color::RGB(0x375623)
        } else {
            Color::RGB(0xC00000)
        });
    ws.write_number_with_format(row, 1, excedent, &exc_money)?;
    row += 2;

    // ── VIREMENTS AUX FONDS SPÉCIAUX ────────────────────────────────────────
    if total_transferts > 0.0 {
        ws.write_with_format(row, 0, "VIREMENTS AUX FONDS SPÉCIAUX", &fmt_section)?;
        row += 1;
        write_money_row_if(ws, &mut row, "  Virement au fond de prévoyance", transfert_prev, &fmt_bold, &fmt_money)?;
        write_money_row_if(ws, &mut row, "  Virement au fond d'auto-assurance", transfert_auto, &fmt_bold, &fmt_money)?;
        write_money_row_if(ws, &mut row, "  Retour vers le compte d'opération", transfert_oper, &fmt_bold, &fmt_money)?;
        ws.write_with_format(row, 0, "TOTAL DES VIREMENTS", &fmt_total)?;
        ws.write_number_with_format(row, 1, total_transferts, &fmt_total_money)?;
        row += 1;
    }

    // ── SOLDE COMPTE D'OPÉRATION ─────────────────────────────────────────────
    if data.fund_balances.compte_operation_debut != 0.0 {
        row += 1;
        ws.merge_range(row, 0, row, 1, "SOLDE DU COMPTE D'OPÉRATION", &fmt_section)?;
        row += 1;
        ws.write_with_format(row, 0, "  Solde au début de l'exercice", &fmt_bold)?;
        ws.write_number_with_format(row, 1, data.fund_balances.compte_operation_debut, &fmt_money)?;
        row += 1;

        let ops_net: f64 = ops_txns.iter().map(|t| t.amount).sum();
        let solde_fin_ops = data.fund_balances.compte_operation_debut + ops_net;
        ws.write_with_format(row, 0, "  Solde à fin de l'exercice", &fmt_bold)?;
        ws.write_number_with_format(row, 1, solde_fin_ops, &fmt_money)?;
    }

    Ok(())
}

// ─── Feuille 3 : Fond de prévoyance ─────────────────────────────────────────
fn add_prevoyance_sheet(wb: &mut Workbook, data: &ReportData) -> Result<()> {
    let ws = wb.add_worksheet();
    ws.set_name("Fond de prévoyance")?;
    ws.set_column_width(0, 52)?;
    ws.set_column_width(1, 20)?;
    let fmt_h = header_fmt();
    let fmt_b = Format::new().set_bold();
    let fmt_m = money_fmt();
    let fmt_t = total_money_fmt();
    let fmt_tl = total_fmt();

    let mut row: u32 = 0;
    ws.merge_range(row, 0, row, 1, "FOND DE PRÉVOYANCE", &fmt_h)?;
    row += 1;
    ws.merge_range(
        row, 0, row, 1,
        &format!("Exercice {}", year_label(data)),
        &Format::new().set_italic().set_align(FormatAlign::Center),
    )?;
    row += 2;

    // Solde début
    ws.write_with_format(row, 0, &format!("Solde au {}", french_date_short(data.period_start)), &fmt_b)?;
    ws.write_number_with_format(row, 1, data.fund_balances.fond_prevoyance_debut, &fmt_m)?;
    row += 1;

    // Contributions (virements depuis le compte opérations)
    let contributions: f64 = data.transactions.iter()
        .filter(|t| matches!(t.category, Some(Category::TransfertFondPrevoyance)))
        .map(|t| t.amount.abs())
        .sum();
    ws.write_with_format(row, 0, "  Cotisations reçues au cours de l'exercice", &fmt_b)?;
    ws.write_number_with_format(row, 1, contributions, &fmt_m)?;
    row += 1;

    // Intérêts sur le compte d'épargne (exclure virements entrants Ignorer)
    let interets_prev: f64 = data.transactions.iter()
        .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::FondsPrevoyance))
        .filter(|t| t.amount > 0.0 && !matches!(t.category, Some(Category::Ignorer)))
        .map(|t| t.amount)
        .sum();
    if interets_prev > 0.0 {
        ws.write_with_format(row, 0, "  Intérêts et revenus de placement", &fmt_b)?;
        ws.write_number_with_format(row, 1, interets_prev, &fmt_m)?;
        row += 1;
    }

    // Dépenses imputées au fond (tous les retraits, y compris virements sortants)
    let depenses_prev: f64 = data.transactions.iter()
        .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::FondsPrevoyance))
        .filter(|t| t.amount < 0.0)
        .map(|t| t.amount.abs())
        .sum();
    if depenses_prev > 0.0 {
        ws.write_with_format(row, 0, "  Dépenses imputées au fond", &fmt_b)?;
        ws.write_number_with_format(row, 1, -depenses_prev, &fmt_m)?;
        row += 1;
    }

    row += 1;
    let solde_fin = data.fund_balances.fond_prevoyance_debut + contributions + interets_prev - depenses_prev;
    ws.write_with_format(row, 0, &format!("Solde au {}", french_date_short(data.period_end)), &fmt_tl)?;
    ws.write_number_with_format(row, 1, solde_fin, &fmt_t)?;

    row += 2;
    ws.merge_range(
        row, 0, row, 1,
        "Note: Le fond de prévoyance doit représenter au moins 5% du budget annuel \
         (art. 1071 CCQ, Loi 16).",
        &Format::new().set_italic().set_font_size(9.0),
    )?;

    Ok(())
}

// ─── Feuille 4 : Fond d'auto-assurance ──────────────────────────────────────
fn add_auto_assurance_sheet(wb: &mut Workbook, data: &ReportData) -> Result<()> {
    let ws = wb.add_worksheet();
    ws.set_name("Fond d'auto-assurance")?;
    ws.set_column_width(0, 52)?;
    ws.set_column_width(0, 52)?;
    ws.set_column_width(1, 20)?;

    let fmt_h = header_fmt();
    let fmt_b = Format::new().set_bold();
    let fmt_m = money_fmt();
    let fmt_t = total_money_fmt();
    let fmt_tl = total_fmt();

    let mut row: u32 = 0;
    ws.merge_range(row, 0, row, 1, "FOND D'AUTO-ASSURANCE", &fmt_h)?;
    row += 1;
    ws.merge_range(
        row, 0, row, 1,
        &format!("Exercice {}", year_label(data)),
        &Format::new().set_italic().set_align(FormatAlign::Center),
    )?;
    row += 2;

    ws.write_with_format(row, 0, &format!("Solde au {}", french_date_short(data.period_start)), &fmt_b)?;
    ws.write_number_with_format(row, 1, data.fund_balances.fond_auto_assurance_debut, &fmt_m)?;
    row += 1;

    let contributions: f64 = data.transactions.iter()
        .filter(|t| matches!(t.category, Some(Category::TransfertFondAutoAssurance)))
        .map(|t| t.amount.abs())
        .sum();
    ws.write_with_format(row, 0, "  Cotisations reçues au cours de l'exercice", &fmt_b)?;
    ws.write_number_with_format(row, 1, contributions, &fmt_m)?;
    row += 1;

    let interets_auto: f64 = data.transactions.iter()
        .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::FondsAutoAssurance))
        .filter(|t| t.amount > 0.0 && !matches!(t.category, Some(Category::Ignorer)))
        .map(|t| t.amount)
        .sum();
    if interets_auto > 0.0 {
        ws.write_with_format(row, 0, "  Intérêts et revenus de placement", &fmt_b)?;
        ws.write_number_with_format(row, 1, interets_auto, &fmt_m)?;
        row += 1;
    }

    let depenses_auto: f64 = data.transactions.iter()
        .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::FondsAutoAssurance))
        .filter(|t| t.amount < 0.0)
        .map(|t| t.amount.abs())
        .sum();
    if depenses_auto > 0.0 {
        ws.write_with_format(row, 0, "  Dépenses imputées au fond", &fmt_b)?;
        ws.write_number_with_format(row, 1, -depenses_auto, &fmt_m)?;
        row += 1;
    }

    row += 1;
    let solde_fin = data.fund_balances.fond_auto_assurance_debut + contributions + interets_auto - depenses_auto;
    ws.write_with_format(row, 0, &format!("Solde au {}", french_date_short(data.period_end)), &fmt_tl)?;
    ws.write_number_with_format(row, 1, solde_fin, &fmt_t)?;

    Ok(())
}

// ─── Feuille 5 : Détail des transactions ────────────────────────────────────
fn add_transactions_sheet(wb: &mut Workbook, data: &ReportData) -> Result<()> {
    let ws = wb.add_worksheet();
    ws.set_name("Transactions")?;
    ws.set_column_width(0, 12)?;
    ws.set_column_width(1, 42)?;
    ws.set_column_width(2, 16)?;
    ws.set_column_width(3, 36)?;
    ws.set_column_width(4, 24)?;

    let fmt_col = Format::new()
        .set_bold()
        .set_background_color(BLEU_FONCE)
        .set_font_color(Color::White)
        .set_border(FormatBorder::Thin);
    let fmt_even = Format::new().set_background_color(GRIS_CLAIR);
    let fmt_money_even = Format::new()
        .set_background_color(GRIS_CLAIR)
        .set_num_format("#,##0.00 $");
    let fmt_odd = Format::new();
    let fmt_money_odd = money_fmt();

    ws.write_with_format(0, 0, "Date", &fmt_col)?;
    ws.write_with_format(0, 1, "Description", &fmt_col)?;
    ws.write_with_format(0, 2, "Montant ($)", &fmt_col)?;
    ws.write_with_format(0, 3, "Catégorie", &fmt_col)?;
    ws.write_with_format(0, 4, "Compte", &fmt_col)?;

    let mut row: u32 = 1;
    let mut total: f64 = 0.0;

    for txn in data.transactions.iter() {
        if matches!(txn.category, Some(Category::Ignorer) | None) {
            continue;
        }

        let account_name = data.accounts.iter()
            .find(|a| a.id == txn.account_id)
            .map(|a| format!("{} ({})", a.id, a.role.label()))
            .unwrap_or_else(|| txn.account_id.clone());

        let cat_label = txn.category.as_ref()
            .map(|c| c.display_label())
            .unwrap_or_default();

        let is_even = row % 2 == 0;
        let fmt_row = if is_even { &fmt_even } else { &fmt_odd };
        let fmt_m = if is_even { &fmt_money_even } else { &fmt_money_odd };

        ws.write_with_format(row, 0, txn.date.format("%Y-%m-%d").to_string(), fmt_row)?;
        ws.write_with_format(row, 1, &txn.name, fmt_row)?;
        ws.write_number_with_format(row, 2, txn.amount, fmt_m)?;
        ws.write_with_format(row, 3, &cat_label, fmt_row)?;
        ws.write_with_format(row, 4, &account_name, fmt_row)?;

        total += txn.amount;
        row += 1;
    }

    // Total
    let fmt_total = total_fmt();
    let fmt_total_m = total_money_fmt();
    ws.write_with_format(row + 1, 0, "TOTAL", &fmt_total)?;
    ws.write_number_with_format(row + 1, 2, total, &fmt_total_m)?;

    Ok(())
}

// ─── Feuille 6 : Prévisionnel ────────────────────────────────────────────────
fn add_forecast_sheet(wb: &mut Workbook, data: &ReportData, forecast: &ForecastData) -> Result<()> {
    let ws = wb.add_worksheet();
    ws.set_name(&format!("Prévisionnel {}", data.year + 1))?;
    ws.set_column_width(0, 52)?;
    ws.set_column_width(1, 20)?;
    let fmt_h = header_fmt();
    let fmt_s = section_fmt();
    let fmt_b = Format::new().set_bold();
    let fmt_m = money_fmt();
    let fmt_t = total_money_fmt();
    let fmt_tl = total_fmt();
    let fmt_note = Format::new().set_italic().set_font_size(9.0);

    let inf = 1.0 + forecast.inflation_pct / 100.0;
    let next_year = data.year + 1;
    let mut row: u32 = 0;

    ws.merge_range(row, 0, row, 1, &format!("BUDGET PRÉVISIONNEL {}-{}", next_year, next_year + 1), &fmt_h)?;
    row += 1;
    ws.merge_range(
        row, 0, row, 1,
        &format!("Basé sur un taux d'inflation de {:.1}%", forecast.inflation_pct),
        &Format::new().set_italic().set_align(FormatAlign::Center),
    )?;
    row += 2;

    // Calcul des dépenses de l'année courante par catégorie
    let ops_txns: Vec<&Transaction> = data.transactions.iter()
        .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::Operations))
        .collect();

    let assurances = sum_category(&ops_txns.iter().map(|t| *t).collect::<Vec<_>>(), |c| matches!(c, Category::Assurances));
    let syndicat = sum_category(&ops_txns.iter().map(|t| *t).collect::<Vec<_>>(), |c| matches!(c, Category::FraisSyndicatHorizontal));
    let travaux = sum_category(&ops_txns.iter().map(|t| *t).collect::<Vec<_>>(), |c| matches!(c, Category::Travaux));
    let frais_banc = sum_category(&ops_txns.iter().map(|t| *t).collect::<Vec<_>>(), |c| matches!(c, Category::FraisBancaires));
    let frais_admin = sum_category(&ops_txns.iter().map(|t| *t).collect::<Vec<_>>(), |c| matches!(c, Category::FraisAdministratifs));

    // ── REVENUS PRÉVUS ───────────────────────────────────────────────────────
    ws.write_with_format(row, 0, "REVENUS PRÉVUS", &fmt_s)?;
    row += 1;

    let frais_condo_prevus = if forecast.new_condo_fee_per_unit > 0.0 {
        forecast.new_condo_fee_per_unit * forecast.nb_logements as f64 * 12.0
    } else {
        sum_category(&ops_txns.iter().map(|t| *t).collect::<Vec<_>>(), |c| matches!(c, Category::FraisCondo { .. }))
    };

    write_money_row(ws, row, "  Contributions des copropriétaires", frais_condo_prevus, &fmt_b, &fmt_m)?;
    row += 1;
    if forecast.new_condo_fee_per_unit > 0.0 {
        let per_unit = forecast.new_condo_fee_per_unit;
        ws.write_with_format(
            row, 0,
            &format!("    ({} logements × {:.2}$/mois × 12 mois)", forecast.nb_logements, per_unit),
            &fmt_note,
        )?;
        row += 1;
    }

    let total_revenus_prevus = frais_condo_prevus;
    row += 1;
    ws.write_with_format(row, 0, "TOTAL DES REVENUS PRÉVUS", &fmt_tl)?;
    ws.write_number_with_format(row, 1, total_revenus_prevus, &fmt_t)?;
    row += 2;

    // ── CHARGES PRÉVUES ──────────────────────────────────────────────────────
    ws.write_with_format(row, 0, "CHARGES PRÉVUES", &fmt_s)?;
    row += 1;

    let mut total_charges_prevues = 0.0;

    let _write_charge = |ws: &mut Worksheet, r: &mut u32, label: &str, base: f64| -> Result<()> {
        if base > 0.0 {
            let projected = base * inf;
            ws.write_with_format(*r, 0, label, &fmt_b)?;
            ws.write_number_with_format(*r, 1, projected, &fmt_m)?;
            *r += 1;
        }
        Ok(())
    };

    if assurances > 0.0 {
        let v = assurances * inf;
        ws.write_with_format(row, 0, "  Assurances", &fmt_b)?;
        ws.write_number_with_format(row, 1, v, &fmt_m)?;
        total_charges_prevues += v;
        row += 1;
    }
    if syndicat > 0.0 {
        let v = syndicat * inf;
        ws.write_with_format(row, 0, "  Frais syndicat horizontal", &fmt_b)?;
        ws.write_number_with_format(row, 1, v, &fmt_m)?;
        total_charges_prevues += v;
        row += 1;
    }
    if travaux > 0.0 {
        let v = travaux * inf;
        ws.write_with_format(row, 0, "  Travaux et entretien", &fmt_b)?;
        ws.write_number_with_format(row, 1, v, &fmt_m)?;
        total_charges_prevues += v;
        row += 1;
    }
    if frais_banc > 0.0 {
        let v = frais_banc * inf;
        ws.write_with_format(row, 0, "  Frais bancaires", &fmt_b)?;
        ws.write_number_with_format(row, 1, v, &fmt_m)?;
        total_charges_prevues += v;
        row += 1;
    }
    if frais_admin > 0.0 {
        let v = frais_admin * inf;
        ws.write_with_format(row, 0, "  Frais administratifs", &fmt_b)?;
        ws.write_number_with_format(row, 1, v, &fmt_m)?;
        total_charges_prevues += v;
        row += 1;
    }

    // Dépenses exceptionnelles planifiées
    for exp in &forecast.planned_expenses {
        ws.write_with_format(row, 0, &format!("  {} (prévu)", exp.description), &fmt_b)?;
        ws.write_number_with_format(row, 1, exp.amount, &fmt_m)?;
        total_charges_prevues += exp.amount;
        row += 1;
    }

    row += 1;
    ws.write_with_format(row, 0, "TOTAL DES CHARGES PRÉVUES", &fmt_tl)?;
    ws.write_number_with_format(row, 1, total_charges_prevues, &fmt_t)?;
    row += 2;

    // ── RÉSULTAT ─────────────────────────────────────────────────────────────
    let excedent_prevu = total_revenus_prevus - total_charges_prevues;
    let color = if excedent_prevu >= 0.0 {
        Color::RGB(0x375623)
    } else {
        Color::RGB(0xC00000)
    };
    let fmt_exc = Format::new().set_bold().set_font_color(color);
    let fmt_exc_m = Format::new().set_bold().set_num_format("#,##0.00 $").set_font_color(color);

    ws.write_with_format(row, 0, "EXCÉDENT (DÉFICIT) PRÉVU", &fmt_exc)?;
    ws.write_number_with_format(row, 1, excedent_prevu, &fmt_exc_m)?;
    row += 2;

    // ── FOND DE PRÉVOYANCE CIBLE ─────────────────────────────────────────────
    if forecast.target_fond_prevoyance > 0.0 {
        ws.write_with_format(row, 0, "OBJECTIF FOND DE PRÉVOYANCE", &fmt_s)?;
        row += 1;
        ws.write_with_format(row, 0, "  Montant cible", &fmt_b)?;
        ws.write_number_with_format(row, 1, forecast.target_fond_prevoyance, &fmt_m)?;
        row += 1;

        // Solde du fond de prévoyance actuel (fin d'exercice courant)
        let contributions_prev: f64 = data.transactions.iter()
            .filter(|t| matches!(t.category, Some(Category::TransfertFondPrevoyance)))
            .map(|t| t.amount.abs())
            .sum();
        let interets_prev_fund: f64 = data.transactions.iter()
            .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::FondsPrevoyance))
            .filter(|t| t.amount > 0.0 && !matches!(t.category, Some(Category::Ignorer)))
            .map(|t| t.amount)
            .sum();
        let depenses_prev_fund: f64 = data.transactions.iter()
            .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::FondsPrevoyance))
            .filter(|t| t.amount < 0.0)
            .map(|t| t.amount.abs())
            .sum();
        let solde_fond_prev_actuel = data.fund_balances.fond_prevoyance_debut
            + contributions_prev + interets_prev_fund - depenses_prev_fund;

        // Excédent actuel (compte d'opérations, même logique que l'État des résultats)
        // let ops_filtered: Vec<&Transaction> = data.transactions.iter()
        //     .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::Operations))
        //     .filter(|t| !matches!(t.category, Some(Category::Ignorer) | None))
        //     .collect();
        // let revenus_ops_act: f64 = ops_filtered.iter()
        //     .filter(|t| matches!(t.category, Some(Category::FraisCondo { .. } | Category::Interets | Category::AutreRevenu)))
        //     .map(|t| t.amount.abs())
        //     .sum();
        // let interets_epargne_act: f64 = data.transactions.iter()
        //     .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id
        //         && matches!(a.role, AccountRole::FondsPrevoyance | AccountRole::FondsAutoAssurance)))
        //     .filter(|t| t.amount > 0.0 && !matches!(t.category, Some(Category::Ignorer)))
        //     .map(|t| t.amount)
        //     .sum();
        // let charges_act: f64 = ops_filtered.iter()
        //     .filter(|t| matches!(t.category, Some(
        //         Category::Assurances | Category::FraisSyndicatHorizontal | Category::Travaux
        //         | Category::FraisBancaires | Category::FraisAdministratifs
        //         | Category::RemboursementMembre { .. } | Category::UtilisationFondAutoAssurance
        //     )))
        //     .map(|t| t.amount.abs())
        //     .sum();
        // let excedent_actuel = revenus_ops_act + interets_epargne_act - charges_act;

        let solde_compte_ops_actuel: f64 = data.fund_balances.compte_operation_debut
            + data.transactions.iter()
                .filter(|t| data.accounts.iter().any(|a| a.id == t.account_id && a.role == AccountRole::Operations))
                .map(|t| t.amount)
                .sum::<f64>();

        // Solde estimé = fond de prévoyance actuel + solde compte d'opération actuel + gains prévus
        let solde_actuel_prev = solde_fond_prev_actuel + solde_compte_ops_actuel + excedent_prevu;
        let manque = (forecast.target_fond_prevoyance - solde_actuel_prev).max(0.0);

        ws.write_with_format(row, 0, "  Solde estimé fin d'exercice actuel", &fmt_b)?;
        ws.write_number_with_format(row, 1, solde_actuel_prev, &fmt_m)?;
        row += 1;

        if manque > 0.0 {
            ws.write_with_format(
                row, 0,
                &format!("  → À cotiser pour atteindre l'objectif ({} logements)", forecast.nb_logements),
                &Format::new().set_bold().set_font_color(Color::RGB(0xC00000)),
            )?;
            let per_unit = if forecast.nb_logements > 0 {
                manque / forecast.nb_logements as f64
            } else {
                manque
            };
            ws.write_number_with_format(
                row, 1, per_unit,
                &Format::new().set_bold().set_num_format("#,##0.00 $").set_font_color(Color::RGB(0xC00000)),
            )?;
        } else {
            ws.merge_range(row, 0, row, 1, "✓ Objectif déjà atteint", &Format::new().set_bold().set_font_color(Color::RGB(0x375623)))?;
        }
    }

    Ok(())
}

// ─── Helpers de formatage ────────────────────────────────────────────────────

fn header_fmt() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(14.0)
        .set_font_color(Color::White)
        .set_background_color(BLEU_FONCE)
        .set_align(FormatAlign::Center)
}

fn section_fmt() -> Format {
    Format::new()
        .set_bold()
        .set_font_size(11.0)
        .set_font_color(BLEU_FONCE)
        .set_background_color(BLEU_CLAIR)
}

fn money_fmt() -> Format {
    Format::new().set_num_format("#,##0.00 $")
}

fn money_neg_fmt() -> Format {
    Format::new()
        .set_num_format("#,##0.00 $")
        .set_font_color(Color::RGB(0xC00000))
}

fn total_fmt() -> Format {
    Format::new()
        .set_bold()
        .set_border(FormatBorder::Thin)
}

fn total_money_fmt() -> Format {
    Format::new()
        .set_bold()
        .set_num_format("#,##0.00 $")
        .set_border(FormatBorder::Thin)
}

fn write_money_row(
    ws: &mut Worksheet,
    row: u32,
    label: &str,
    amount: f64,
    fmt_label: &Format,
    fmt_money: &Format,
) -> Result<()> {
    ws.write_with_format(row, 0, label, fmt_label)?;
    ws.write_number_with_format(row, 1, amount, fmt_money)?;
    Ok(())
}

fn write_money_row_if(
    ws: &mut Worksheet,
    row: &mut u32,
    label: &str,
    amount: f64,
    fmt_label: &Format,
    fmt_money: &Format,
) -> Result<()> {
    if amount > 0.0 {
        write_money_row(ws, *row, label, amount, fmt_label, fmt_money)?;
        *row += 1;
    }
    Ok(())
}

fn sum_category<F>(txns: &[&Transaction], predicate: F) -> f64
where
    F: Fn(&Category) -> bool,
{
    txns.iter()
        .filter(|t| t.category.as_ref().map(|c| predicate(c)).unwrap_or(false))
        .map(|t| t.amount.abs())
        .sum()
}
