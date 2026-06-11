use anyhow::Context;
use clap::Parser;
use clap::Subcommand;
use sha1::Digest;
use sha1::Sha1;
use std::fs;
use std::net::SocketAddrV4;
use std::path::PathBuf;

use crate::peer::MessageTag;
use crate::{bencoder::Decoder, torrent::Torrent};

mod bencoder;
mod peer;
mod torrent;
mod tracker;

#[derive(Subcommand)]
enum Command {
    Decode {
        value: String,
    },
    Info {
        path: PathBuf,
    },
    Peers {
        path: PathBuf,
    },
    Handshake {
        path: PathBuf,
        peer_addr: String,
    },

    #[command(name = "download_piece")]
    DownloadPiece {
        #[arg(short = 'o')]
        output: PathBuf,
        torrent: PathBuf,
        piece_index: usize,
    },

    Download {
        #[arg(short = 'o')]
        output: PathBuf,
        torrent: PathBuf,
    },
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
            let tracker_response = torrent.discover_peers_ips().await?;
            for addr in &tracker_response.peers {
                println!("{addr}");
            }
        }
        Command::Handshake { path, peer_addr } => {
            let bytes = fs::read(&path)?;
            let torrent = Torrent::try_from(bytes)?;
            let peer_addr = peer_addr.parse::<SocketAddrV4>()?;

            let handshake = torrent.do_handshake(peer_addr).await?.1;

            println!("Peer ID: {}", hex::encode(handshake.peer_id));
        }
        Command::DownloadPiece {
            output,
            torrent,
            piece_index,
        } => {
            let bytes = fs::read(&torrent)?;
            let torrent = Torrent::try_from(bytes)?;
            let peer_ips = torrent.discover_peers_ips().await?.peers;

            let mut peer = torrent
                .do_handshake(peer_ips[0])
                .await
                .context("handshake")?
                .0;

            // wait for bitfield
            let (tag, _) = peer.recv_message().await?;
            if !matches!(tag, MessageTag::Bitfield) {
                anyhow::bail!(format!("expected Bitfield, got {}", tag))
            }

            // send interested
            peer.send_message(MessageTag::Interested, &[]).await?;

            // wait for unchoke
            let (tag, _) = peer.recv_message().await?;
            if !matches!(tag, MessageTag::Unchoke) {
                anyhow::bail!(format!("expected Unchoke, got {}", tag))
            }

            let piece_data = peer.download_piece(&torrent, piece_index).await?;

            fs::write(output, piece_data)?;
        }

        Command::Download { output, torrent } => {
            let bytes = fs::read(&torrent)?;
            let torrent = Torrent::try_from(bytes)?;
            let peer_ips = torrent.discover_peers_ips().await?.peers;

            let mut peer = torrent
                .do_handshake(peer_ips[0])
                .await
                .context("handshake")?
                .0;

            // wait for bitfield
            let (tag, _) = peer.recv_message().await?;
            if !matches!(tag, MessageTag::Bitfield) {
                anyhow::bail!(format!("expected Bitfield, got {}", tag))
            }

            // send interested
            peer.send_message(MessageTag::Interested, &[]).await?;

            // wait for unchoke
            let (tag, _) = peer.recv_message().await?;
            if !matches!(tag, MessageTag::Unchoke) {
                anyhow::bail!(format!("expected Unchoke, got {}", tag))
            }

            let mut result = vec![0u8; torrent.info.length];
            let num_pieces = torrent.info.pieces.len() / 20;

            for piece_idx in 0..num_pieces {
                let piece = peer.download_piece(&torrent, piece_idx).await?;
                let begin = piece_idx * torrent.info.plength;

                result[begin..begin + piece.len()].copy_from_slice(&piece);
            }

            fs::write(output, result)?;
        }
    }

    Ok(())
}
