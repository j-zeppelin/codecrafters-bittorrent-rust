use std::env;

use crate::{parser::Parser, torrent::Torrent};

mod parser;
mod torrent;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().collect();
    let command = &args[1];

    if command == "decode" {
        let mut parser = Parser::new(&args[2].as_bytes());

        let decoded_value = parser.parse()?;
        println!("{}", decoded_value.to_string());
    } else if command == "info" {
        let torrent = Torrent::parse(&args[2])?;

        println!("Tracker URL: {}", torrent.announce);
        println!("Length: {}", torrent.info.length);
    } else {
        println!("unknown command: {}", args[1])
    }

    Ok(())
}
