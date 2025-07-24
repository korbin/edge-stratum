use crate::{Difficulty, Header, Target};
use core::fmt;
use heapless::{String, Vec};
use serde::{Deserialize, Serialize};
use serde_json_core::from_str;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Method {
    #[serde(rename = "mining.configure")]
    Configure,
    #[serde(rename = "mining.subscribe")]
    Subscribe,
    #[serde(rename = "mining.authorize")]
    Authorize,
    #[serde(rename = "mining.submit")]
    Submit,
    #[serde(rename = "mining.notify")]
    Notify,
    #[serde(rename = "mining.suggest_difficulty")]
    SuggestDifficulty,
    #[serde(rename = "mining.set_difficulty")]
    SetDifficulty,
    #[serde(rename = "mining.set_version_mask")]
    SetVersionMask,
    #[serde(rename = "mining.set_extranonce")]
    SetExtranonce,
}

impl Method {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Configure => "mining.configure",
            Self::Subscribe => "mining.subscribe",
            Self::Authorize => "mining.authorize",
            Self::Submit => "mining.submit",
            Self::Notify => "mining.notify",
            Self::SuggestDifficulty => "mining.suggest_difficulty",
            Self::SetDifficulty => "mining.set_difficulty",
            Self::SetVersionMask => "mining.set_version_mask",
            Self::SetExtranonce => "mining.set_extranonce",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "mining.configure" => Some(Self::Configure),
            "mining.subscribe" => Some(Self::Subscribe),
            "mining.authorize" => Some(Self::Authorize),
            "mining.submit" => Some(Self::Submit),
            "mining.notify" => Some(Self::Notify),
            "mining.suggest_difficulty" => Some(Self::SuggestDifficulty),
            "mining.set_difficulty" => Some(Self::SetDifficulty),
            "mining.set_version_mask" => Some(Self::SetVersionMask),
            "mining.set_extranonce" => Some(Self::SetExtranonce),
            _ => None,
        }
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ParseError {
    UnexpectedEvent,
    MissingField,
    InvalidFormat,
    BufferTooSmall,
    JsonError,
    HexDecodeError,
    InvalidHexLength,
    HeaplessError,
}

trait DeHex<'de, D>: Sized
where
    D: serde::Deserializer<'de>,
{
    fn deserialize(deserializer: D) -> Result<Self, D::Error>;
}

impl<'de, D, const N: usize> DeHex<'de, D> for heapless::Vec<u8, N>
where
    D: serde::Deserializer<'de>,
{
    fn deserialize(deserializer: D) -> Result<Self, D::Error> {
        let s = <&str>::deserialize(deserializer)?;
        let mut result = Self::new();
        result
            .resize(s.len() / 2, 0)
            .map_err(|_| serde::de::Error::custom("Destination buffer too small"))?;

        hex::decode_to_slice(s, result.as_mut())
            .map_err(|_| serde::de::Error::custom("Error decoding hex string"))?;
        Ok(result)
    }
}

impl<'de, D, const N: usize> DeHex<'de, D> for [u8; N]
where
    D: serde::Deserializer<'de>,
{
    fn deserialize(deserializer: D) -> Result<Self, D::Error> {
        let s = <&str>::deserialize(deserializer)?;
        let mut result = [0; N];

        hex::decode_to_slice(s, result.as_mut())
            .map_err(|_| serde::de::Error::custom("Error decoding hex string"))?;
        Ok(result)
    }
}

impl<'de, D> DeHex<'de, D> for u32
where
    D: serde::Deserializer<'de>,
{
    fn deserialize(deserializer: D) -> Result<Self, D::Error> {
        let s = <&str>::deserialize(deserializer)?;
        u32::from_str_radix(s, 16)
            .map_err(|_| serde::de::Error::custom("Error decoding hex string"))
    }
}

impl<'de, D, T> DeHex<'de, D> for Option<T>
where
    D: serde::Deserializer<'de>,
    T: DeHex<'de, D>,
{
    fn deserialize(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Some)
    }
}

pub type JobId = String<48>;
pub type Extranonce = Vec<u8, 32>;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Job {
    pub id: JobId,
    pub prev_block_hash: [u8; 32],
    pub coinbase1: Vec<u8, 512>,
    pub coinbase2: Vec<u8, 512>,
    pub merkle_branches: Vec<[u8; 32], 16>,
    pub version: u32,
    pub nbits: u32,
    pub ntime: u32,
    pub clean_jobs: bool,
}

impl Job {
    pub fn into_header(
        &self,
        extranonce1: &[u8],
        extranonce2: &[u8],
        version: Option<u32>,
        ntime: Option<u32>,
    ) -> Result<Header, ()> {
        Header::from_job(self, extranonce1, extranonce2, version, ntime)
    }

    /// Get the target from the nbits field
    pub fn target(&self) -> Target {
        Self::nbits_to_target(self.nbits)
    }

    /// Get the difficulty from the nbits field
    pub fn difficulty(&self) -> Difficulty {
        // Convert compact bits (nbits) to full target, then to difficulty
        self.target().to_difficulty()
    }

    /// Convert nbits (compact target representation) to full 256-bit target
    fn nbits_to_target(nbits: u32) -> crate::Target {
        let exponent = (nbits >> 24) as usize;
        let mantissa = nbits & 0x00ffffff;

        let mut target = [0u8; 32];

        if exponent <= 3 {
            // Special case for small exponents
            let mantissa_bytes = mantissa.to_be_bytes();
            let start = 3 - exponent;
            for i in 0..exponent {
                target[i] = mantissa_bytes[start + i];
            }
        } else {
            // Normal case
            let mantissa_bytes = mantissa.to_be_bytes();
            let byte_index = 32 - exponent;

            if byte_index < 32 {
                // Copy mantissa bytes (skip the leading zero byte)
                for i in 0..3 {
                    if byte_index + i < 32 {
                        target[byte_index + i] = mantissa_bytes[i + 1];
                    }
                }
            }
        }

        crate::Target::new(target)
    }

    /// Get the timestamp as a chrono DateTime
    #[cfg(feature = "chrono")]
    pub fn time(&self) -> chrono::DateTime<chrono::Utc> {
        use chrono::{TimeZone, Utc};
        // ntime is a Unix timestamp (seconds since epoch)
        Utc.timestamp_opt(self.ntime as i64, 0).single().unwrap()
    }

    /// Extract the block height from the coinbase transaction
    /// Assumes BIP34 compliance where height is encoded in the coinbase script
    pub fn height(&self) -> Result<u32, ParseError> {
        // The coinbase1 contains the first part of the coinbase transaction
        // Skip the version (4 bytes) and input count (1 byte)
        // Skip the previous output (32 bytes hash + 4 bytes index)
        // The script length comes next, followed by the height

        if self.coinbase1.len() < 42 {
            return Err(ParseError::InvalidFormat);
        }

        // Position after version(4) + input_count(1) + prev_output_hash(32) + prev_output_index(4)
        let script_start = 41;

        if self.coinbase1.len() <= script_start {
            return Err(ParseError::InvalidFormat);
        }

        // Get script length (variable length integer)
        let (_script_len, script_len_size) = Self::parse_var_int(&self.coinbase1[script_start..])?;
        let height_data_start = script_start + script_len_size;

        if self.coinbase1.len() < height_data_start + 1 {
            return Err(ParseError::InvalidFormat);
        }

        // Parse the height from the script
        // BIP34: height is encoded as a compact size followed by little-endian bytes
        let height_len = self.coinbase1[height_data_start] as usize;

        if height_len == 0 || height_len > 4 {
            return Err(ParseError::InvalidFormat);
        }

        let height_start = height_data_start + 1;
        if self.coinbase1.len() < height_start + height_len {
            return Err(ParseError::InvalidFormat);
        }

        // Read height as little-endian
        let mut height = 0u32;
        for i in 0..height_len {
            height |= (self.coinbase1[height_start + i] as u32) << (i * 8);
        }

        Ok(height)
    }

    /// Parse a variable length integer (Bitcoin's compact size encoding)
    fn parse_var_int(data: &[u8]) -> Result<(usize, usize), ParseError> {
        if data.is_empty() {
            return Err(ParseError::InvalidFormat);
        }

        let first_byte = data[0];
        match first_byte {
            0..=252 => Ok((first_byte as usize, 1)),
            253 => {
                if data.len() < 3 {
                    return Err(ParseError::InvalidFormat);
                }
                let value = u16::from_le_bytes([data[1], data[2]]) as usize;
                Ok((value, 3))
            }
            254 => {
                if data.len() < 5 {
                    return Err(ParseError::InvalidFormat);
                }
                let value = u32::from_le_bytes([data[1], data[2], data[3], data[4]]) as usize;
                Ok((value, 5))
            }
            255 => {
                if data.len() < 9 {
                    return Err(ParseError::InvalidFormat);
                }
                // For script length, we don't expect values > u32::MAX
                let value = u32::from_le_bytes([data[1], data[2], data[3], data[4]]) as usize;
                Ok((value, 9))
            }
        }
    }
}

fn deserialize_hex<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: DeHex<'de, D>,
    D: serde::Deserializer<'de>,
{
    T::deserialize(deserializer)
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Request<P> {
    pub id: Option<i64>,
    pub method: Method,
    pub params: P,
}

impl<P: Serialize> Request<P> {
    pub fn new(method: Method, params: P, id: Option<i64>) -> Self {
        Self { id, method, params }
    }

    pub fn to_bytes<const N: usize>(&self) -> Result<Vec<u8, N>, ParseError> {
        serde_json_core::to_vec(self).map_err(|_| ParseError::BufferTooSmall)
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Response {
    Subscribe {
        subscription_id: String<48>,
        extranonce1: Extranonce,
        extranonce2_size: usize,
    },
    Authorize {
        authorized: bool,
    },
    Notify(Job),
    Error {
        error_code: i32,
        error_message: String<128>,
    },
    Configure {
        version_rolling: Option<bool>,
        version_rolling_mask: Option<u32>,
        minimum_difficulty: Option<bool>,
    },
    Submit {
        accepted: bool,
    },
    SetDifficulty {
        difficulty: Difficulty,
    },
    SuggestDifficulty {
        accepted: bool,
    },
    SetVersionMask {
        mask: u32,
    },
    SetExtranonce {
        extranonce1: Extranonce,
        extranonce2_size: usize,
    },
}

impl Response {
    pub(crate) fn parse<F>(json: &str, mut id_to_method: F) -> Result<Self, ParseError>
    where
        F: FnMut(i64) -> Option<Method>,
    {
        #[derive(Debug, Deserialize, Serialize)]
        pub struct ResultOnly<P> {
            pub result: P,
        }

        #[derive(Debug, Deserialize, Serialize)]
        pub struct ParamsOnly<P> {
            pub params: P,
        }

        let id = Self::parse_id(json)?;

        match id {
            Some(id) => {
                let error = Self::parse_error(json).map_err(|_e| ParseError::JsonError)?;
                if let Some((error_code, error_message)) = error {
                    return Ok(Self::Error {
                        error_code,
                        error_message,
                    });
                }

                let method = id_to_method(id).ok_or(ParseError::JsonError)?;

                match method {
                    Method::Subscribe => {
                        #[derive(Debug, Deserialize, Serialize)]
                        pub struct SubscribeResult(
                            pub  ((
                                heapless::String<48>, // method
                                heapless::String<48>, // subscriber_id
                            ),),
                            #[serde(deserialize_with = "deserialize_hex")] pub Extranonce, // extranonce1
                            pub usize, // extranonce2_size
                        );

                        let (
                            ResultOnly {
                                result:
                                    SubscribeResult(
                                        ((_, subscription_id),),
                                        extranonce1,
                                        extranonce2_size,
                                    ),
                            },
                            _,
                        ) = from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::Subscribe {
                            subscription_id,
                            extranonce1,
                            extranonce2_size,
                        });
                    }
                    Method::Authorize => {
                        let (ResultOnly { result: authorized }, _) =
                            from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::Authorize { authorized });
                    }
                    Method::Configure => {
                        #[derive(Debug, Deserialize, Serialize)]
                        pub struct ConfigureResult {
                            #[serde(default, rename = "version-rolling")]
                            pub version_rolling: Option<bool>,
                            #[serde(
                                default,
                                rename = "version-rolling.mask",
                                deserialize_with = "deserialize_hex"
                            )]
                            pub version_rolling_mask: Option<u32>,
                            #[serde(default, rename = "minimum-difficulty")]
                            minimum_difficulty: Option<bool>,
                        }

                        let (
                            ResultOnly {
                                result:
                                    ConfigureResult {
                                        version_rolling,
                                        version_rolling_mask,
                                        minimum_difficulty,
                                    },
                            },
                            _,
                        ) = from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::Configure {
                            version_rolling,
                            version_rolling_mask,
                            minimum_difficulty,
                        });
                    }
                    Method::Submit => {
                        let (ResultOnly { result: accepted }, _) =
                            from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::Submit { accepted });
                    }

                    Method::SuggestDifficulty => {
                        let (ResultOnly { result: accepted }, _) =
                            from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::SuggestDifficulty { accepted });
                    }
                    _ => Err(ParseError::JsonError),
                }
            }
            None => {
                let method = Self::parse_method(json)?.ok_or(ParseError::JsonError)?;

                match method {
                    Method::SetDifficulty => {
                        let (
                            ParamsOnly {
                                params: (difficulty,),
                            },
                            _,
                        ) = from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::SetDifficulty {
                            difficulty: Difficulty(difficulty),
                        });
                    }
                    Method::Notify => {
                        #[derive(Debug, Deserialize, Serialize)]
                        pub struct NotifyMerkleBranch(
                            #[serde(deserialize_with = "deserialize_hex")] pub [u8; 32],
                        );

                        // For mining.notify params - using tuple struct for array deserialization
                        #[derive(Debug, Deserialize, Serialize)]
                        pub struct NotifyParams(
                            pub heapless::String<48>,                                    // id
                            #[serde(deserialize_with = "deserialize_hex")] pub [u8; 32], // prev_block_hash
                            #[serde(deserialize_with = "deserialize_hex")]
                            pub  heapless::Vec<u8, 512>, // coinbase1
                            #[serde(deserialize_with = "deserialize_hex")]
                            pub  heapless::Vec<u8, 512>, // coinbase2
                            pub heapless::Vec<NotifyMerkleBranch, 16>, // merkle_branch
                            #[serde(deserialize_with = "deserialize_hex")] pub u32, // version
                            #[serde(deserialize_with = "deserialize_hex")] pub u32, // nbits
                            #[serde(deserialize_with = "deserialize_hex")] pub u32, // ntime
                            pub bool,                                  // clean_jobs
                        );

                        let (
                            ParamsOnly {
                                params:
                                    NotifyParams(
                                        id,
                                        mut prev_block_hash,
                                        coinbase1,
                                        coinbase2,
                                        merkle_branches,
                                        version,
                                        nbits,
                                        ntime,
                                        clean_jobs,
                                    ),
                            },
                            _,
                        ) = from_str(json).map_err(|_| ParseError::JsonError)?;

                        for chunk in prev_block_hash.chunks_exact_mut(4) {
                            chunk.reverse();
                        }

                        let job = Job {
                            id,
                            prev_block_hash,
                            coinbase1,
                            coinbase2,
                            merkle_branches: merkle_branches.iter().map(|b| b.0).collect(),
                            version,
                            nbits,
                            ntime,
                            clean_jobs,
                        };

                        return Ok(Self::Notify(job));
                    }

                    Method::SetVersionMask => {
                        let (ParamsOnly { params: (mask,) }, _) =
                            from_str(json).map_err(|_| ParseError::JsonError)?;

                        return Ok(Self::SetVersionMask { mask });
                    }

                    e => {
                        // Unknown
                        error!("Unexpected method {:?}", e);
                        return Err(ParseError::UnexpectedEvent);
                    }
                }
            }
        }
    }

    fn parse_id(json: &str) -> Result<Option<i64>, ParseError> {
        #[derive(Deserialize)]
        struct IdOnly {
            id: Option<i64>,
        }

        let (res, _rem) = from_str::<IdOnly>(json).map_err(|_e| ParseError::JsonError)?;

        Ok(res.id)
    }

    fn parse_method(json: &str) -> Result<Option<Method>, ParseError> {
        #[derive(Deserialize)]
        struct MethodOnly {
            method: Option<Method>,
        }

        let (res, _rem) = from_str::<MethodOnly>(json).map_err(|_e| ParseError::JsonError)?;

        Ok(res.method)
    }

    fn parse_error(json: &str) -> Result<Option<(i32, heapless::String<128>)>, ParseError> {
        #[derive(Deserialize)]
        struct ErrorOnly {
            error: Option<(i32, heapless::String<128>, Option<heapless::String<32>>)>,
        }

        let (res, _rem) = from_str::<ErrorOnly>(json).map_err(|_e| ParseError::JsonError)?;

        if let Some(x) = res.error {
            return Ok(Some((x.0, x.1)));
        }

        Ok(None)
    }
}
