use clap::{Parser, Subcommand};
use findmykindle_core::ssh::KindleClient;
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
    /// Quick recon check on the Kindle over native SSH
    CheckKindle {
        #[arg(long, default_value = "192.168.0.242")]
        host: String,
        #[arg(long, default_value = "2222")]
        port: u16,
        #[arg(long, default_value = "root")]
        user: String,
        #[arg(long, default_value = "")]
        password: String,
    },
    /// Deploy haystack_beacon and the KUAL extension to the Kindle over native SSH/SCP
    Deploy {
        #[arg(long, default_value = "192.168.0.242")]
        host: String,
        #[arg(long, default_value = "2222")]
        port: u16,
        #[arg(long, default_value = "root")]
        user: String,
        #[arg(long, default_value = "")]
        password: String,
        #[arg(long, default_value = "haystack_beacon")]
        binary: PathBuf,
        #[arg(long, default_value = "extensions/kindle_findmy")]
        kual_dir: PathBuf,
    },
}

fn connect_kindle(host: &str, port: u16, user: &str, password: &str) -> KindleClient {
    let addr = format!("{host}:{port}");
    match KindleClient::connect(&addr, user, password) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("SSH connect failed ({addr}): {e}");
            std::process::exit(1);
        }
    }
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
            println!("Wrote {}/kindle.keys and {}/haystack.key", out.display(), out.display());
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
        Commands::CheckKindle { host, port, user, password } => {
            let client = connect_kindle(&host, port, &user, &password);
            match client.check_kindle() {
                Ok(out) => print!("{out}"),
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Deploy { host, port, user, password, binary, kual_dir } => {
            let client = connect_kindle(&host, port, &user, &password);
            if let Err(e) = client.upload_file(&binary, "/mnt/us/haystack_beacon", 0o755) {
                eprintln!("Binary upload failed: {e}");
                std::process::exit(1);
            }
            if let Err(e) = client.upload_dir(&kual_dir, "/mnt/us/extensions/kindle_findmy") {
                eprintln!("KUAL extension upload failed: {e}");
                std::process::exit(1);
            }
            println!("Deployed haystack_beacon and KUAL extension to {host}:{port}");
        }
    }
}
