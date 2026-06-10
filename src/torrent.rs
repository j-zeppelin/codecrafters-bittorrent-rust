use anyhow::Ok;
use bytes::Bytes;
use sha1::{Digest, Sha1};

use crate::bencoder::{self, Data, Decoder, Encoder};

pub struct Torrent {
    pub announce: reqwest::Url,
    pub info: TorrentInfo,
}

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
}
