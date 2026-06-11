use anyhow::Context;
use clap::Parser;
use clap::Subcommand;
use std::fs;
use std::net::SocketAddrV4;
use std::path::PathBuf;
use std::vec;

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

            let piece_amount = torrent.info.length.div_ceil(torrent.info.plength);
            let p_size = if piece_index == piece_amount - 1
                && torrent.info.length % torrent.info.plength != 0
            {
                torrent.info.length % torrent.info.plength
            } else {
                torrent.info.plength
            };

            let mut piece_data = vec![0u8; p_size];
            let mut begin = 0;

            while begin < p_size {
                let length = std::cmp::min(16 * 1024, p_size - begin);

                dbg!(length);
                let mut payload = Vec::new();
                payload.extend_from_slice(&(piece_index as u32).to_be_bytes());
                payload.extend_from_slice(&(begin as u32).to_be_bytes());
                payload.extend_from_slice(&(length as u32).to_be_bytes());

                peer.send_message(MessageTag::Request, &payload).await?;

                let (tag, block) = peer.recv_message().await?;
                if !matches!(tag, MessageTag::Piece) {
                    anyhow::bail!(format!("expected Piece, got {}", tag))
                }

                piece_data[begin..begin + length].copy_from_slice(&block[8..]);
                begin += length;
            }
            fs::write(output, piece_data)?;
        }
    }

    Ok(())
}
