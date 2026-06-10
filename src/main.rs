use std::fs;
use std::io::Read;
use std::io::Write;
use std::net::SocketAddrV4;

use anyhow::Context;
use clap::Parser;
use clap::Subcommand;
use rand::RngExt;
use rand::distr::Alphanumeric;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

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
    Handshake { path: String, peer_addr: String },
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
            println!("{}", decoded_value);
        }
        Command::Info { path } => {
            let bytes = fs::read(&path)?;
            let torrent = Torrent::try_from(bytes)?;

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
            let bytes = fs::read(&path)?;
            let torrent = Torrent::try_from(bytes)?;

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
            for addr in &tracker_response.peers {
                println!("{addr}");
            }
        }
        Command::Handshake { path, peer_addr } => {
            let bytes = fs::read(&path)?;
            let torrent = Torrent::try_from(bytes)?;

            let socket_addr: SocketAddrV4 = peer_addr.parse().context("parse peer address")?;

            let mut stream = TcpStream::connect(socket_addr).await?;
            stream.write_all(&[19u8]).await?;
            stream.write_all(b"BitTorrent protocol").await?;
            stream.write_all(&[0; 8]).await?;
            stream.write_all(&torrent.info_hash()).await?;
            stream.write_all(generate_peer_id().as_bytes()).await?;

            let mut res = vec![0u8; 68];
            stream.read_exact(&mut res).await?;

            println!("Peer ID: {}", hex::encode(&res[48..]));
        }
    }

    Ok(())
}

fn generate_peer_id() -> String {
    rand::rng()
        .sample_iter(&Alphanumeric)
        .take(20)
        .map(char::from)
        .collect()
}
