use std::env;

use sha1::{Digest, Sha1};

use crate::{
    bencoder::{Data, Decoder, Encoder},
    torrent::Torrent,
};

mod bencoder;
mod torrent;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().collect();
    let command = &args[1];

    if command == "decode" {
        let mut parser = Decoder::new(&args[2].as_bytes());

        let decoded_value = parser.parse()?;
        println!("{}", decoded_value.to_string());
    } else if command == "info" {
        let torrent = Torrent::parse(&args[2])?;

        println!("Tracker URL: {}", torrent.announce);
        println!("Length: {}", torrent.info.length);

        let encoded_info = Encoder::default().encode(&Data::from(&torrent.info));
        let mut hasher = Sha1::new();
        hasher.update(encoded_info);
        let hash = hasher.finalize();
        println!("Info Hash: {}", hex::encode(hash));

        println!("Piece Length: {}", torrent.info.plength);
        println!("Piece Hashes:");
        for piece in torrent.info.pieces.chunks(20) {
            println!("{}", hex::encode(piece));
        }
    } else {
        println!("unknown command: {}", args[1])
    }

    Ok(())
}
