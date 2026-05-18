mod app;
mod categories;
mod excel;
#[macro_use]
mod log;
mod models;
mod ofx;
mod ui;

use std::io;
use std::time::Duration;

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use app::{App, Screen};

fn main() -> Result<()> {
    // Sur Windows, activer le Virtual Terminal Processing pour les couleurs ANSI
    #[cfg(windows)]
    {
        if !crossterm::ansi_support::supports_ansi() {
            eprintln!("Attention: ce terminal ne supporte pas les couleurs ANSI. Utilisez Windows Terminal ou PowerShell.");
        }
    }

    // Initialiser le terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal);

    // Restaurer le terminal dans tous les cas
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(e) = result {
        eprintln!("Erreur: {}", e);
        std::process::exit(1);
    }

    Ok(())
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
    let mut app = App::new();

    loop {
        // Afficher l'écran courant
        terminal.draw(|f| ui::render(f, &app))?;

        // Si on est sur l'écran "Parsing", lancer l'analyse dans le même cycle
        if matches!(app.screen, Screen::Parsing { .. }) {
            terminal.draw(|f| ui::render(f, &app))?;
            app.do_parse();
            terminal.draw(|f| ui::render(f, &app))?;
            continue;
        }

        // Si on est sur l'écran "Generating", lancer la génération
        if matches!(app.screen, Screen::Generating) {
            terminal.draw(|f| ui::render(f, &app))?;
            app.do_generate_excel();
            terminal.draw(|f| ui::render(f, &app))?;
            continue;
        }

        // Demande d'ouverture du sélecteur de dossier natif
        if app.request_folder_dialog {
            app.request_folder_dialog = false;

            // Quitter temporairement l'interface TUI
            disable_raw_mode()?;
            execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

            let picked = open_folder_dialog();

            // Réentrer dans l'interface TUI
            enable_raw_mode()?;
            execute!(terminal.backend_mut(), EnterAlternateScreen)?;
            terminal.clear()?;

            if let Some(path) = picked {
                app.set_folder_from_dialog(path);
            }
            continue;
        }

        // Lire les événements clavier (timeout 100ms pour éviter de bloquer)
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                // Sur Windows/Linux, certains terminaux envoient Press et Release
                if key.kind == KeyEventKind::Press {
                    app.handle_key(key);
                }
            }
        }

        if app.should_quit {
            break;
        }
    }

    Ok(())
}

/// Ouvre la boîte de dialogue native pour sélectionner un dossier.
/// Retourne None si annulé ou si aucun affichage graphique n'est disponible.
fn open_folder_dialog() -> Option<std::path::PathBuf> {
    #[cfg(not(feature = "native-dialogs"))]
    return None;

    #[cfg(feature = "native-dialogs")]
    {
        native_dialog::DialogBuilder::file()
            .set_title("Sélectionner le dossier contenant les fichiers OFX")
            .open_single_dir()
            .show()
            .unwrap_or(None)
    }
}
