use std::{collections::BTreeMap, fmt, str::from_utf8};

use anyhow::Context;

use crate::torrent::Info;

#[derive(Debug, Clone)]
pub enum Data {
    Number(i64),
    Str(Vec<u8>),
    List(Vec<Data>),
    Dict(BTreeMap<Vec<u8>, Data>),
}

impl From<&Info> for Data {
    fn from(value: &Info) -> Self {
        let mut map: BTreeMap<Vec<u8>, Data> = BTreeMap::new();
        map.insert(
            "length".as_bytes().to_vec(),
            Data::Number(value.length as i64),
        );
        map.insert(
            "piece length".as_bytes().to_vec(),
            Data::Number(value.plength as i64),
        );

        map.insert(
            "name".as_bytes().to_vec(),
            Data::Str(value.name.as_bytes().to_vec()),
        );

        map.insert(
            "pieces".as_bytes().to_vec(),
            Data::Str(value.pieces.clone()),
        );

        Self::Dict(map)
    }
}

impl fmt::Display for Data {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Data::Number(num) => write!(f, "{num}"),
            Data::Str(bytes) => write!(f, "\"{}\"", String::from_utf8_lossy(bytes)),
            Data::List(items) => {
                write!(f, "[")?;
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ",")?;
                    }

                    write!(f, "{item}")?;
                }
                write!(f, "]")
            }
            Data::Dict(map) => {
                write!(f, "{{")?;

                for (idx, (k, v)) in map.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "\"{}\":{v}", String::from_utf8_lossy(k))?;
                }
                write!(f, "}}")
            }
        }
    }
}

impl Data {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Number(_) => "number",
            Self::Str(_) => "str",
            Self::List(_) => "list",
            Self::Dict(_) => "dict",
        }
    }
}

pub struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn peek_next(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn find_idx(&self, byte: u8) -> anyhow::Result<usize> {
        self.data[self.pos..]
            .iter()
            .position(|d| *d == byte)
            .map(|idx| idx + self.pos)
            .context(format!("byte not found: {}", byte as char))
    }

    pub fn parse(&mut self) -> anyhow::Result<Data> {
        let Some(next) = self.peek_next() else {
            return Err(anyhow::anyhow!("got empty string"));
        };

        match next {
            b'i' => self.parse_int(),
            b'0'..=b'9' => self.parse_string(),
            b'l' => self.parse_list(),
            b'd' => self.parse_dict(),
            other => Err(anyhow::anyhow!(format!(
                "Unexpected character: {}",
                other as char
            ))),
        }
    }

    fn parse_int(&mut self) -> anyhow::Result<Data> {
        self.pos += 1; // skip i

        let end_idx = self.find_idx(b'e')?;
        let num: i64 = from_utf8(&self.data[self.pos..end_idx])
            .context(format!("invalid utf-8 in int"))?
            .parse()?;

        self.pos = end_idx + 1; // skip e
        Ok(Data::Number(num))
    }

    fn parse_string(&mut self) -> anyhow::Result<Data> {
        let colon_idx = self.find_idx(b':')?;
        let start_idx = colon_idx + 1;

        let len: usize = from_utf8(&self.data[self.pos..colon_idx])
            .context("invalid utf-8 in int")?
            .parse()?;

        let str = &self.data[start_idx..(start_idx + len)];
        self.pos = start_idx + len;

        Ok(Data::Str(str.to_vec()))
    }

    fn parse_list(&mut self) -> anyhow::Result<Data> {
        self.pos += 1; //skip l
        let mut res: Vec<Data> = vec![];

        while self.peek_next() != Some(b'e') && self.data.len() != self.pos + 1 {
            res.push(self.parse()?);
        }
        self.pos += 1; // skip e

        Ok(Data::List(res))
    }

    fn parse_dict(&mut self) -> anyhow::Result<Data> {
        self.pos += 1; // skip d
        let mut res: BTreeMap<Vec<u8>, Data> = BTreeMap::new();

        while self.peek_next() != Some(b'e') && self.data.len() != self.pos + 1 {
            let k = self.parse()?;
            let v = self.parse()?;

            let key = match k {
                Data::Str(bytes) => bytes,
                _ => return Err(anyhow::anyhow!("dict key must be of type string"))?,
            };

            res.insert(key, v);
        }

        self.pos += 1; // skip e

        Ok(Data::Dict(res))
    }

    pub fn get_str(dict: &BTreeMap<Vec<u8>, Data>, key: &str) -> anyhow::Result<String> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            Data::Str(bytes) => Ok(String::from_utf8(bytes.clone())?),
            other => Err(anyhow::anyhow!("expected str, got {}", other.type_name())),
        }
    }

    pub fn get_bytes(dict: &BTreeMap<Vec<u8>, Data>, key: &str) -> anyhow::Result<Vec<u8>> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            Data::Str(bytes) => Ok(bytes.to_vec()),
            other => Err(anyhow::anyhow!("expected bytes, got {}", other.type_name())),
        }
    }

    pub fn get_num(dict: &BTreeMap<Vec<u8>, Data>, key: &str) -> anyhow::Result<i64> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            Data::Number(num) => Ok(*num),
            other => Err(anyhow::anyhow!("expected num, got {}", other.type_name())),
        }
    }

    #[allow(unused)]
    pub fn get_list(dict: &BTreeMap<Vec<u8>, Data>, key: &str) -> anyhow::Result<Vec<Data>> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            Data::List(list) => Ok(list.to_vec()),
            other => Err(anyhow::anyhow!("expected list, got {}", other.type_name())),
        }
    }

    pub fn get_dict(
        dict: &BTreeMap<Vec<u8>, Data>,
        key: &str,
    ) -> anyhow::Result<BTreeMap<Vec<u8>, Data>> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            Data::Dict(dict) => Ok(dict.clone()),
            other => Err(anyhow::anyhow!("expected dict, got {}", other.type_name())),
        }
    }
}

#[derive(Default)]
pub struct Encoder {
    target: Vec<u8>,
}

impl Encoder {
    pub fn encode(&mut self, data: &Data) -> Vec<u8> {
        match data {
            Data::Number(num) => {
                self.target.push(b'i');
                self.target.extend_from_slice(num.to_string().as_bytes());
                self.target.push(b'e');
            }
            Data::Str(str) => {
                let len = str.len();
                self.target.extend_from_slice(len.to_string().as_bytes());
                self.target.push(b':');
                self.target.extend(str);
            }
            Data::List(list) => {
                self.target.push(b'l');
                for item in list {
                    self.encode(item);
                }
                self.target.push(b'e');
            }
            Data::Dict(map) => {
                self.target.push(b'd');
                for (k, v) in map {
                    self.target
                        .extend_from_slice(k.len().to_string().as_bytes());
                    self.target.push(b':');
                    self.target.extend_from_slice(k);
                    self.encode(v);
                }
                self.target.push(b'e');
            }
        };

        self.target.clone()
    }
}
