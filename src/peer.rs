use std::net::SocketAddrV4;

use anyhow::Context;
use sha1::{Digest, Sha1};
use strum_macros::{Display, EnumString};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use crate::torrent::Torrent;

#[repr(C)]
pub struct Handshake {
    pub length: u8,
    pub bittorrent: [u8; 19],
    pub reserved: [u8; 8],
    pub info_hash: [u8; 20],
    pub peer_id: [u8; 20],
}

impl Handshake {
    pub fn new(info_hash: [u8; 20], peer_id: [u8; 20]) -> Self {
        Self {
            length: 19,
            bittorrent: *b"BitTorrent protocol",
            reserved: [0; 8],
            info_hash,
            peer_id,
        }
    }
}

#[repr(u8)]
#[derive(EnumString, Display)]
pub enum MessageTag {
    Choke = 0,
    Unchoke = 1,
    Interested = 2,
    NotInterested = 3,
    Have = 4,
    Bitfield = 5,
    Request = 6,
    Piece = 7,
    Cancel = 8,
}

#[derive(Debug)]
pub struct Peer {
    stream: TcpStream,
}

impl Peer {
    pub async fn open(addr: SocketAddrV4) -> anyhow::Result<Self> {
        let stream = TcpStream::connect(addr).await?;
        Ok(Self { stream: stream })
    }

    pub async fn send_handshake(&mut self, mut handshake: Handshake) -> anyhow::Result<Handshake> {
        const HANDSHAKE_SIZE: usize = std::mem::size_of::<Handshake>();

        let bytes = &mut handshake as *mut Handshake as *mut [u8; HANDSHAKE_SIZE];
        let bytes: &mut [u8; HANDSHAKE_SIZE] = unsafe { &mut *bytes };

        self.stream
            .write_all(bytes)
            .await
            .context("write handshake")?;
        self.stream
            .read_exact(bytes)
            .await
            .context("read handshake")?;

        Ok(handshake)
    }

    pub async fn send_message(&mut self, tag: MessageTag, payload: &[u8]) -> anyhow::Result<()> {
        let len = (1 + payload.len()) as u32;
        self.stream.write_all(&len.to_be_bytes()).await?;
        self.stream.write_all(&[tag as u8]).await?;
        self.stream.write_all(payload).await?;
        Ok(())
    }

    pub async fn recv_message(&mut self) -> anyhow::Result<(MessageTag, Vec<u8>)> {
        let mut len_buf = [0u8; 4];
        self.stream.read_exact(&mut len_buf).await?;
        let len = u32::from_be_bytes(len_buf) as usize;

        let mut buf = vec![0u8; len];
        self.stream.read_exact(&mut buf).await?;

        let tag = match buf[0] {
            0 => MessageTag::Choke,
            1 => MessageTag::Unchoke,
            2 => MessageTag::Interested,
            3 => MessageTag::NotInterested,
            4 => MessageTag::Have,
            5 => MessageTag::Bitfield,
            6 => MessageTag::Request,
            7 => MessageTag::Piece,
            8 => MessageTag::Cancel,
            t => anyhow::bail!("unknown message tag: {t}"),
        };

        Ok((tag, buf[1..].to_vec()))
    }

    pub async fn download_piece(
        &mut self,
        torrent: &Torrent,
        idx: usize,
    ) -> anyhow::Result<Vec<u8>> {
        let piece_amount = torrent.info.length.div_ceil(torrent.info.plength);
        let p_size = if idx == piece_amount - 1 && torrent.info.length % torrent.info.plength != 0 {
            torrent.info.length % torrent.info.plength
        } else {
            torrent.info.plength
        };

        let mut piece_data = vec![0u8; p_size];
        let mut begin = 0;

        while begin < p_size {
            let length = std::cmp::min(16 * 1024, p_size - begin);

            let mut payload = Vec::new();
            payload.extend_from_slice(&(idx as u32).to_be_bytes());
            payload.extend_from_slice(&(begin as u32).to_be_bytes());
            payload.extend_from_slice(&(length as u32).to_be_bytes());

            self.send_message(MessageTag::Request, &payload).await?;

            let (tag, block) = self.recv_message().await?;
            anyhow::ensure!(
                matches!(tag, MessageTag::Piece),
                "expected Piece, got {}",
                tag
            );

            piece_data[begin..begin + length].copy_from_slice(&block[8..]);
            begin += length;
        }

        let expected_hash = &torrent.info.pieces[idx * 20..(idx + 1) * 20];
        let actual_hash = Sha1::digest(&piece_data);
        if expected_hash != actual_hash.as_slice() {
            anyhow::bail!(format!(
                "hashes do not match!\nexpected: {}\ngot: {:^50}",
                hex::encode(expected_hash),
                hex::encode(&actual_hash)
            ))
        }

        Ok(piece_data.to_vec())
    }
}
