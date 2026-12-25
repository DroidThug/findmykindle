use clap::{Parser, Subcommand};
use findmykindle_core::{keygen, seed};
use std::path::PathBuf;
use std::process::Command;

#[derive(Parser)]
#[command(name = "findmykindle-cli", about = "Host CLI for findmykindle")]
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
    /// Quick recon check on the Kindle over SSH
    CheckKindle {
        #[arg(long, default_value = "root@192.168.0.242")]
        host: String,
        #[arg(long, default_value = "2222")]
        port: u16,
    },
    /// Deploy haystack_beacon and the KUAL extension to the Kindle
    Deploy {
        #[arg(long, default_value = "root@192.168.0.242")]
        host: String,
        #[arg(long, default_value = "2222")]
        port: u16,
        #[arg(long, default_value = "haystack_beacon")]
        binary: PathBuf,
        #[arg(long, default_value = "extensions/kindle_findmy")]
        kual_dir: PathBuf,
    },
}

fn run_cmd(prog: &str, args: &[&str]) -> i32 {
    match Command::new(prog).args(args).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("Failed to execute {prog}: {e}");
            1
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
        Commands::CheckKindle { host, port } => {
            let p = port.to_string();
            let code = run_cmd(
                "ssh",
                &[
                    "-p", &p, &host,
                    "ls -la /dev/stpbt && cat /sys/class/power_supply/bd71827_bat/capacity 2>/dev/null; status findmykindle 2>&1 || true",
                ],
            );
            std::process::exit(code);
        }
        Commands::Deploy { host, port, binary, kual_dir } => {
            let p = port.to_string();
            let bin = binary.to_string_lossy();
            let kual = kual_dir.to_string_lossy();
            let dst_bin = format!("{host}:/mnt/us/haystack_beacon");
            let dst_kual = format!("{host}:/mnt/us/extensions/");
            if run_cmd("scp", &["-P", &p, &bin, &dst_bin]) != 0 {
                std::process::exit(1);
            }
            let code = run_cmd("scp", &["-r", "-P", &p, &kual, &dst_kual]);
            std::process::exit(code);
        }
    }
}
