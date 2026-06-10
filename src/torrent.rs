use std::{fs, path::PathBuf};

use anyhow::Ok;
use sha1::{Digest, Sha1};

use crate::bencoder::{Data, Decoder, Encoder};

pub struct Torrent {
    pub announce: reqwest::Url,
    pub info: Info,
}

pub struct Info {
    pub length: usize,
    pub name: String,
    pub plength: usize,
    pub pieces: Vec<u8>,
}

impl Torrent {
    pub fn parse<T: Into<PathBuf>>(filepath: T) -> anyhow::Result<Torrent> {
        let content = fs::read(filepath.into())?;
        let parsed_content = Decoder::new(&content).parse()?;

        match parsed_content {
            crate::bencoder::Data::Dict(d) => {
                let announce = Decoder::get_str(&d, "announce")?;
                let info = Decoder::get_dict(&d, "info")?;

                let length = Decoder::get_num(&info, "length")? as usize;
                let name = Decoder::get_str(&info, "name")?;
                let plength = Decoder::get_num(&info, "piece length")? as usize;
                let pieces = Decoder::get_bytes(&info, "pieces")?;

                Ok(Self {
                    announce: reqwest::Url::parse(&announce)?,
                    info: Info {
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

    pub fn info_hash(&self) -> [u8; 20] {
        let encoded_info = Encoder::default().encode(&Data::from(&self.info));
        let mut hasher = Sha1::new();
        hasher.update(encoded_info);
        hasher.finalize().into()
    }
}
