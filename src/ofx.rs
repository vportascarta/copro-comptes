use anyhow::{anyhow, Context, Result};
use chrono::NaiveDate;
use encoding_rs::WINDOWS_1252;
use std::collections::HashSet;
use std::path::Path;

use crate::models::{AccountInfo, AccountRole, AccountType, Transaction};

pub struct ParsedOFX {
    pub accounts: Vec<AccountInfo>,
    pub transactions: Vec<Transaction>,
}

/// Parse tous les fichiers OFX/QFX d'un dossier et retourne les données fusionnées.
pub fn parse_folder(folder: &Path) -> Result<ParsedOFX> {
    let mut all_accounts: Vec<AccountInfo> = Vec::new();
    let mut all_transactions: Vec<Transaction> = Vec::new();
    let mut seen_fitids: HashSet<(String, String)> = HashSet::new();

    let entries = std::fs::read_dir(folder)
        .with_context(|| format!("Impossible d'ouvrir le dossier: {}", folder.display()))?;

    let mut ofx_files: Vec<std::path::PathBuf> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy().to_lowercase();
            s.ends_with(".ofx") || s.ends_with(".qfx")
        })
        .map(|e| e.path())
        .collect();

    ofx_files.sort();

    if ofx_files.is_empty() {
        return Err(anyhow!(
            "Aucun fichier OFX trouvé dans ce dossier.\n\
             Veuillez y placer vos relevés mensuels (.ofx ou .qfx)."
        ));
    }

    for file_path in &ofx_files {
        let result = parse_ofx_file(file_path)
            .with_context(|| format!("Erreur dans le fichier: {}", file_path.display()))?;

        // Dédupliquer les comptes par ID — conserver le solde le plus récent
        for account in result.accounts {
            if let Some(existing) = all_accounts.iter_mut().find(|a| a.id == account.id) {
                // Mettre à jour balance et balance_date si on a un relevé plus récent
                if account.balance_date > existing.balance_date {
                    existing.balance = account.balance;
                    existing.balance_date = account.balance_date;
                }
            } else {
                all_accounts.push(account);
            }
        }

        // Dédupliquer les transactions par (account_id, FITID)
        // Desjardins peut réutiliser le même FITID dans des comptes différents
        for txn in result.transactions {
            let key = (txn.account_id.clone(), txn.id.clone());
            if !seen_fitids.contains(&key) {
                seen_fitids.insert(key);
                all_transactions.push(txn);
            }
        }
    }

    // Trier par date
    all_transactions.sort_by_key(|t| t.date);

    Ok(ParsedOFX {
        accounts: all_accounts,
        transactions: all_transactions,
    })
}

/// Parse un fichier OFX individuel (format SGML Desjardins / standard bancaire canadien).
pub fn parse_ofx_file(path: &Path) -> Result<ParsedOFX> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("Impossible de lire: {}", path.display()))?;

    // Détecter l'encodage depuis l'en-tête
    let header = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    let use_cp1252 = header.contains("CHARSET:1252")
        || header.contains("ENCODING:USASCII")
        || header.contains("CHARSET:ISO-8859-1");

    let content: String = if use_cp1252 {
        let (decoded, _, _) = WINDOWS_1252.decode(&bytes);
        decoded.into_owned()
    } else {
        String::from_utf8(bytes.clone()).unwrap_or_else(|_| {
            let (decoded, _, _) = WINDOWS_1252.decode(&bytes);
            decoded.into_owned()
        })
    };

    parse_content(&content)
}

fn parse_content(content: &str) -> Result<ParsedOFX> {
    let ofx_start = content
        .find("<OFX>")
        .ok_or_else(|| anyhow!("Format invalide: balise <OFX> introuvable.\nCe fichier n'est peut-être pas un relevé OFX valide."))?;

    let body = &content[ofx_start..];
    let mut accounts = Vec::new();
    let mut transactions = Vec::new();
    let mut search_from = 0;

    while let Some(rel_pos) = body[search_from..].find("<STMTRS>") {
        let start = search_from + rel_pos;
        let section_end = body[start..]
            .find("</STMTRS>")
            .map(|e| start + e + 9)
            .unwrap_or(body.len());

        let section = &body[start..section_end];

        match parse_stmtrs(section) {
            Ok((account, mut txns)) => {
                let acct_id = account.id.clone();
                for t in txns.iter_mut() {
                    t.account_id = acct_id.clone();
                }
                transactions.extend(txns);
                accounts.push(account);
            }
            Err(e) => {
                eprintln!("Avertissement: impossible de parser un relevé: {}", e);
            }
        }

        search_from = section_end;
    }

    if accounts.is_empty() {
        return Err(anyhow!(
            "Aucun relevé de compte trouvé dans ce fichier OFX.\n\
             Vérifiez que le fichier contient bien des transactions bancaires."
        ));
    }

    Ok(ParsedOFX { accounts, transactions })
}

fn parse_stmtrs(content: &str) -> Result<(AccountInfo, Vec<Transaction>)> {
    let currency = extract_leaf(content, "CURDEF").unwrap_or("CAD").to_string();
    let bank_id = extract_leaf(content, "BANKID").unwrap_or("").to_string();
    let branch_id = extract_leaf(content, "BRANCHID").unwrap_or("").to_string();
    let acct_id = extract_leaf(content, "ACCTID")
        .ok_or_else(|| anyhow!("ACCTID manquant dans le relevé"))?
        .to_string();
    let acct_type_str = extract_leaf(content, "ACCTTYPE").unwrap_or("OTHER");
    let balance: f64 = extract_leaf(content, "BALAMT")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    // Utiliser DTEND (fin de période du relevé) comme clé de fraîcheur,
    // car DTASOF est la date de téléchargement (identique pour tous les fichiers du même jour).
    let balance_date = extract_leaf(content, "DTEND")
        .and_then(|s| parse_ofx_date(s).ok())
        .or_else(|| extract_leaf(content, "DTASOF").and_then(|s| parse_ofx_date(s).ok()))
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap());

    let acct_type = match acct_type_str {
        "CHECKING" => AccountType::Checking,
        "SAVINGS" => AccountType::Savings,
        other => AccountType::Other(other.to_string()),
    };

    let account = AccountInfo {
        id: acct_id.clone(),
        bank_id,
        branch_id,
        account_type: acct_type,
        currency,
        balance,
        balance_date,
        role: AccountRole::Ignorer, // sera assigné par l'utilisateur
    };

    let transactions = parse_transactions(content);
    Ok((account, transactions))
}

fn parse_transactions(content: &str) -> Vec<Transaction> {
    let mut transactions = Vec::new();
    let mut pos = 0;

    while let Some(rel) = content[pos..].find("<STMTTRN>") {
        let start = pos + rel;
        let end = content[start..]
            .find("</STMTTRN>")
            .map(|e| start + e + 10)
            .unwrap_or(content.len());

        let section = &content[start..end];
        if let Ok(txn) = parse_single_transaction(section) {
            transactions.push(txn);
        }
        pos = end;
    }

    transactions
}

fn parse_single_transaction(content: &str) -> Result<Transaction> {
    let trntype = extract_leaf(content, "TRNTYPE").unwrap_or("").to_string();
    let date_str = extract_leaf(content, "DTPOSTED")
        .ok_or_else(|| anyhow!("DTPOSTED manquant"))?;
    let amount: f64 = extract_leaf(content, "TRNAMT")
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| anyhow!("TRNAMT invalide"))?;
    let id = extract_leaf(content, "FITID").unwrap_or("").to_string();
    let name = extract_leaf(content, "NAME").unwrap_or("").to_string();
    let memo = extract_leaf(content, "MEMO").unwrap_or("").to_string();

    let date = parse_ofx_date(date_str)?;

    Ok(Transaction {
        id,
        date,
        amount,
        trntype,
        name,
        memo,
        category: None,
        account_id: String::new(), // sera rempli par l'appelant
    })
}

/// Extrait la valeur d'une balise feuille SGML: <TAG>valeur
fn extract_leaf<'a>(content: &'a str, tag: &str) -> Option<&'a str> {
    let needle = format!("<{}>", tag);
    let pos = content.find(&needle)?;
    let after = &content[pos + needle.len()..];
    let end = after
        .find(|c: char| c == '\n' || c == '\r' || c == '<')
        .unwrap_or(after.len());
    let val = after[..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

/// Parse une date OFX (format YYYYMMDD[HHMMSS...])
fn parse_ofx_date(s: &str) -> Result<NaiveDate> {
    if s.len() < 8 {
        return Err(anyhow!("Date trop courte: '{}'", s));
    }
    NaiveDate::parse_from_str(&s[..8], "%Y%m%d")
        .map_err(|e| anyhow!("Date invalide '{}': {}", s, e))
}
