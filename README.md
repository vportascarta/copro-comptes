# copro-comptes

Terminal UI tool for annual financial reporting of Quebec condo syndicates (syndicats de copropriété).

Reads Desjardins OFX bank statement files, lets the user categorize each transaction, and produces a formatted Excel report.

---

## Tech stack

| Crate | Purpose |
|---|---|
| `ratatui` + `crossterm` | Terminal UI |
| `rust_xlsxwriter` | Excel report generation |
| `chrono` | Date parsing and formatting |
| `encoding_rs` | Windows-1252 → UTF-8 decoding (Desjardins OFX files) |
| `serde` + `serde_json` | Category memory persistence |
| `dirs` | Platform config directory |
| `native-dialog` | Native folder picker (optional feature) |
| `anyhow` | Error handling |

---

## Project structure

```
src/
  main.rs       — Entry point, terminal init, event loop
  app.rs        — Application state machine (screens, transitions, key handling)
  ui.rs         — Ratatui rendering (one function per screen)
  ofx.rs        — OFX SGML parser (Desjardins format, Windows-1252 encoding)
  excel.rs      — Excel report generator (6 sheets)
  models.rs     — Core types: Transaction, Category, AccountRole, FundBalances, ForecastData
  categories.rs — Category memory: learns from past choices, persisted to JSON
  log.rs        — log!() macro writing to ~/.local/share/copro-comptes/debug.log
```

### Screen flow (app.rs `Screen` enum)

```
Welcome
  → FolderPicker        (pick OFX folder)
  → Parsing             (parse all .ofx / .qfx files)
  → AccountMapping      (assign role to each account)
  → Categorizing        (categorize each transaction)
  → FundBalances        (enter opening balances for the 3 funds)
  → ForecastPrompt      (optional: produce next-year budget)
  → ForecastInput       (inflation %, condo fee, target fund, planned expenses)
  → Generating          (write Excel file)
  → Done / Error
```

### Category memory (categories.rs)

Categories are persisted to `~/.config/copro-comptes/categories.json` keyed on a normalized transaction name. On next run the tool suggests the previously used category for matching transactions.

---

## Building

### Native (Linux)

```bash
cargo build --release
```

### All platforms (cross-compilation)

Requires `cargo-zigbuild` and Zig. First-time setup:

```bash
make setup
```

Then:

```bash
make all          # Linux + Windows
make linux
make windows
```

Binaries are placed in `dist/`.

> **Note:** The `native-dialogs` feature (folder picker) is disabled for Windows
> cross-builds (`--no-default-features`) because `native-dialog` links against
> Windows SDK stubs not available in the Zig cross-linker. The app falls back
> to manual path entry on Windows.

---

## OFX format notes

- Desjardins exports SGML OFX (not XML), encoded in **Windows-1252**
- One file per month; the tool accepts up to 12 files named `releve.ofx`, `releve (1).ofx`, …, `releve (10).ofx`
- `LEDGERBAL` / `DTEND` are used to pick the correct balance per account when multiple files cover the same account
- FITID deduplication is keyed on `(account_id, fitid)` because Desjardins reuses the same FITID across different accounts for same-day interest transactions

---

## Excel report sheets

| Sheet | Content |
|---|---|
| Titre | Cover page |
| État des résultats | Income statement (revenues, charges, surplus/deficit) |
| Fond de prévoyance | Reserve fund activity |
| Fond d'auto-assurance | Self-insurance fund activity |
| Transactions | Full transaction detail |
| Prévisionnel N+1 | Optional next-year budget with inflation |

---

## Config & data files

| Path | Content |
|---|---|
| `~/.config/copro-comptes/categories.json` | Learned category mappings |
| `~/.local/share/copro-comptes/debug.log` | Debug log (appended each run) |
