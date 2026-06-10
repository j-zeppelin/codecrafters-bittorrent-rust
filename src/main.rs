use clap::Parser;
use clap::Subcommand;

use crate::tracker::TrackerRequest;
use crate::tracker::TrackerResponse;
use crate::{bencoder::Decoder, torrent::Torrent};

mod bencoder;
mod torrent;
mod tracker;

#[derive(Subcommand)]
enum Command {
    Decode { value: String },
    Info { path: String },
    Peers { path: String },
}

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    match args.command {
        Command::Decode { value } => {
            let mut parser = Decoder::new(value.as_bytes());

            let decoded_value = parser.parse()?;
            println!("{}", decoded_value.to_string());
        }
        Command::Info { path } => {
            let torrent = Torrent::parse(path)?;

            println!("Tracker URL: {}", torrent.announce);
            println!("Length: {}", torrent.info.length);
            println!("Info Hash: {}", hex::encode(torrent.info_hash()));

            println!("Piece Length: {}", torrent.info.plength);
            println!("Piece Hashes:");
            for piece in torrent.info.pieces.chunks(20) {
                println!("{}", hex::encode(piece));
            }
        }
        Command::Peers { path } => {
            let torrent = Torrent::parse(path)?;

            let info_hash: String = torrent
                .info_hash()
                .iter()
                .map(|b| format!("%{b:02x}"))
                .collect();

            let request = TrackerRequest {
                peer_id: String::from("00112233445566778899"),
                port: 6881,
                uploaded: 0,
                downloaded: 0,
                left: torrent.info.length,
                compact: 1,
            };

            let params = serde_urlencoded::to_string(&request)?;
            let tracker_url = format!("{}?{}&info_hash={}", torrent.announce, params, info_hash);

            let client = reqwest::Client::new();
            let bytes = client.get(tracker_url).send().await?.bytes().await?;

            let tracker_response = TrackerResponse::try_from(bytes)?;
            for addr in tracker_response.peers.iter() {
                println!("{addr}");
            }
        }
    }

    Ok(())
}
