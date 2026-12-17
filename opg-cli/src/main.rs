use clap::{Parser, Subcommand};
use opg_core::{generate_keypair, generate_pairing_code};
use opg_net::discovery::{PROTO_VERSION, SERVICE_TYPE};

/// Antarmuka baris perintah (CLI) untuk Open Parental Guard (Pagari Saja)
#[derive(Parser)]
#[command(name = "opg-cli", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Menampilkan informasi protokol dan konstanta jaringan OPG
    Info,
    /// Membuat kode pairing baru dari opg-core
    PairCode,
    /// Menghasilkan pasangan kunci baru dari opg-core
    Keygen,
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Info => {
            println!("Service mDNS : {}", SERVICE_TYPE);
            println!("Versi Proto  : {}", PROTO_VERSION);
        }
        Commands::PairCode => {
            let code = generate_pairing_code();
            println!("Kode Pairing : {}", code);
        }
        Commands::Keygen => {
            let kp = generate_keypair();
            println!("Public Key ({} bytes): {:?}", kp.public.len(), kp.public);
            println!("Secret Key ({} bytes): [tersembunyi]", kp.secret.len());
        }
    }
}
