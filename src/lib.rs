#![cfg_attr(not(feature = "std"), no_std)]
#![allow(async_fn_in_trait)]

use serde::{Deserialize, Serialize};

#[macro_use]
pub mod fmt;

pub mod block;
pub mod difficulty;
pub mod error;
pub mod message;
pub mod sha256d;

#[cfg(feature = "io")]
pub mod io;

pub use block::Header;
pub use difficulty::{Difficulty, Target};
pub use error::{Error, ErrorCode};
pub use message::{Extranonce, Job, JobId, Method, Response};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extensions {
    #[serde(rename = "version-rolling", skip_serializing_if = "Option::is_none")]
    pub version_rolling: Option<VersionRolling>,
    #[serde(rename = "minimum-difficulty", skip_serializing_if = "Option::is_none")]
    pub minimum_difficulty: Option<u64>,
    #[serde(
        rename = "subscribe-extranonce",
        skip_serializing_if = "Option::is_none"
    )]
    pub subscribe_extranonce: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRolling {
    #[serde(rename = "mask")]
    pub mask: u32,
    #[serde(rename = "min-bit-count")]
    pub min_bit_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribeResult {
    pub subscription_id: heapless::String<48>,
    pub extranonce1: message::Extranonce,
    pub extranonce2_size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigureResult {
    pub version_rolling: Option<bool>,
    pub version_rolling_mask: Option<u32>,
    pub minimum_difficulty: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientState {
    Unbound,
    Configured,
    Subscribed,
    Authorized,
}

impl core::fmt::Display for ClientState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unbound => write!(f, "Unbound"),
            Self::Configured => write!(f, "Configured"),
            Self::Subscribed => write!(f, "Subscribed"),
            Self::Authorized => write!(f, "Authorized"),
        }
    }
}
