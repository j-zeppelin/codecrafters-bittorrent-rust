use std::net::SocketAddrV4;

use anyhow::{Context, Ok};
use bytes::Bytes;
use rand::RngExt;
use sha1::{Digest, Sha1};

use crate::{
    bencoder::{self, Data, Decoder, Encoder},
    peer::{Handshake, MessageTag, Peer},
    tracker::{TrackerRequest, TrackerResponse},
};

#[derive(Clone)]
pub struct Torrent {
    pub announce: reqwest::Url,
    pub info: TorrentInfo,
}

#[derive(Clone)]
pub struct TorrentInfo {
    pub length: usize,
    pub name: String,
    pub plength: usize,
    pub pieces: Vec<u8>,
}

impl TryFrom<Vec<u8>> for Torrent {
    type Error = anyhow::Error;

    fn try_from(value: Vec<u8>) -> Result<Self, Self::Error> {
        Torrent::try_from(Bytes::from(value))
    }
}

impl TryFrom<Bytes> for Torrent {
    type Error = anyhow::Error;

    fn try_from(bytes: Bytes) -> Result<Self, Self::Error> {
        let parsed_content = Decoder::new(&bytes).parse()?;

        match parsed_content {
            bencoder::Data::Dict(d) => {
                let announce = Decoder::get_str(&d, "announce")?;
                let info = Decoder::get_dict(&d, "info")?;

                let length = Decoder::get_num(&info, "length")? as usize;
                let name = Decoder::get_str(&info, "name")?;
                let plength = Decoder::get_num(&info, "piece length")? as usize;
                let pieces = Decoder::get_bytes(&info, "pieces")?;

                Ok(Self {
                    announce: reqwest::Url::parse(&announce)?,
                    info: TorrentInfo {
                        length,
                        name,
                        plength,
                        pieces,
                    },
                })
            }
            other => Err(anyhow::anyhow!(format!(
                "Incorrect format when trying to parse torrent file, dict required, {} given",
                other.type_name()
            ))),
        }
    }
}

impl Torrent {
    pub fn info_hash(&self) -> [u8; 20] {
        let encoded_info = Encoder::default().encode(&Data::from(&self.info));
        let mut hasher = Sha1::new();
        hasher.update(encoded_info);
        hasher.finalize().into()
    }

    pub async fn discover_peers_ips(&self) -> anyhow::Result<TrackerResponse> {
        let info_hash: String = self
            .info_hash()
            .iter()
            .map(|b| format!("%{b:02x}"))
            .collect();

        let request = TrackerRequest {
            peer_id: String::from("00112233445566778899"),
            port: 6881,
            uploaded: 0,
            downloaded: 0,
            left: self.info.length,
            compact: 1,
        };

        let params = serde_urlencoded::to_string(&request)?;
        let tracker_url = format!("{}?{}&info_hash={}", self.announce, params, info_hash);

        let client = reqwest::Client::new();
        let bytes = client.get(tracker_url).send().await?.bytes().await?;

        TrackerResponse::try_from(bytes).context("parse TrackerResponse")
    }

    /// convenience function for constructing a Peer and sending a handshake right after
    pub async fn do_handshake(&self, peer: SocketAddrV4) -> anyhow::Result<(Peer, Handshake)> {
        let mut peer = Peer::open(peer).await?;
        let handshake = Handshake::new(self.info_hash(), Self::generate_peer_id());
        let response = peer.send_handshake(handshake).await?;
        Ok((peer, response))
    }

    pub async fn connect_to_peer(&self, ip: SocketAddrV4) -> anyhow::Result<Peer> {
        let (mut peer, _) = self.do_handshake(ip).await?;
        let (tag, _) = peer.recv_message().await?;
        anyhow::ensure!(
            matches!(tag, MessageTag::Bitfield),
            "expected Bitfield, got {}",
            tag
        );

        peer.send_message(MessageTag::Interested, &[]).await?;

        let (tag, _) = peer.recv_message().await?;
        anyhow::ensure!(
            matches!(tag, MessageTag::Unchoke),
            "expected Bitfield, got {}",
            tag
        );

        Ok(peer)
    }

    fn generate_peer_id() -> [u8; 20] {
        rand::rng().random::<[u8; 20]>()
    }
}
