use clap::{Parser, Subcommand};
use findmykindle_core::pair::{pair_upload_file, PairKind, DEFAULT_PAIR_PORT};
use findmykindle_core::{keygen, seed};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "findmykindle-cli", about = "Cross-platform host CLI for findmykindle")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a standalone OpenHaystack / OpenTagViewer P-224 keypair
    Keygen {
        #[arg(long, default_value = ".")]
        out: PathBuf,
    },
    /// Export findmy_seed.txt from tracker.private.json
    ExportSeed {
        #[arg(long, default_value = "esp32-findmy-integration/private/tracker.private.json")]
        tracker: PathBuf,
        #[arg(long, default_value = "findmy_seed.txt")]
        out: PathBuf,
    },
    /// Send findmy_seed.txt or haystack.key to the Kindle's one-shot HTTP pairing server
    Pair {
        /// Kindle IP address or hostname shown on screen
        #[arg(long)]
        host: String,
        /// Pairing server port (default: 8787)
        #[arg(long, default_value_t = DEFAULT_PAIR_PORT)]
        port: u16,
        /// 6-digit one-time PIN shown on the Kindle
        #[arg(long)]
        pin: String,
        /// Credential type: "seed" or "key"
        #[arg(long, default_value = "seed")]
        kind: String,
        /// Local file path to send
        #[arg(long)]
        file: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Keygen { out } => {
            let key = keygen::generate_keypair();
            if let Err(e) = keygen::write_key_files(&key, &out) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
            println!(
                "Wrote {}/kindle.keys and {}/haystack.key",
                out.display(),
                out.display()
            );
            println!("BLE MAC: {}", key.ble_mac);
        }
        Commands::ExportSeed { tracker, out } => {
            let rec = match seed::load_tracker_json(&tracker) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            if let Err(e) = seed::write_seed_file(&rec, &out) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
            println!("Wrote {} (paired_at={})", out.display(), rec.paired_at_unix);
        }
        Commands::Pair {
            host,
            port,
            pin,
            kind,
            file,
        } => {
            let pair_kind = match kind.as_str() {
                "seed" => PairKind::Seed,
                "key" => PairKind::Key,
                other => {
                    eprintln!("Error: unknown --kind '{other}' (expected 'seed' or 'key')");
                    std::process::exit(1);
                }
            };
            match pair_upload_file(&host, port, &pin, pair_kind, &file) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("Pairing failed: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}
