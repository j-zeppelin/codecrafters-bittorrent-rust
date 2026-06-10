use std::net::{Ipv4Addr, SocketAddrV4};

use anyhow::Context;
use bytes::Bytes;
use serde::Serialize;

use crate::bencoder::Decoder;

#[derive(Debug, Serialize)]
pub struct TrackerRequest {
    pub peer_id: String,
    pub port: u16,
    pub uploaded: usize,
    pub downloaded: usize,
    pub left: usize,
    pub compact: u8,
}

#[derive(Debug)]
#[allow(unused)]
pub struct TrackerResponse {
    pub interval: usize,
    pub peers: Vec<SocketAddrV4>,
}

impl TryFrom<Bytes> for TrackerResponse {
    type Error = anyhow::Error;

    fn try_from(bytes: Bytes) -> Result<Self, Self::Error> {
        let mut decoder = Decoder::new(&bytes);
        let parsed_data = decoder.parse()?;

        match parsed_data {
            crate::bencoder::Data::Dict(dict) => {
                let interval =
                    Decoder::get_num(&dict, "interval").context("parse interval")? as usize;
                let peers = Decoder::get_bytes(&dict, "peers").context("parse peers")?;

                let peers: Vec<SocketAddrV4> = peers
                    .chunks(6)
                    .map_while(|chunk| {
                        let port = u16::from_be_bytes(chunk[4..=5].try_into().ok()?);

                        Some(SocketAddrV4::new(
                            Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]),
                            port,
                        ))
                    })
                    .collect();

                Ok(Self { interval, peers })
            }
            other => Err(anyhow::anyhow!(format!(
                "expected dictionary, got {}",
                other.type_name()
            ))),
        }
    }
}
