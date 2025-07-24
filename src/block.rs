use core::fmt;

use crate::sha256d::Sha256d;
use crate::Job;
use heapless::Vec;
use serde::{Deserialize, Serialize};

/// Bitcoin block header
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Header {
    pub version: u32,
    pub prev_block_hash: [u8; 32],
    pub merkle_root: [u8; 32],
    pub time: u32,
    pub bits: u32,
    pub nonce: u32,
}

impl Header {
    /// Serialize block header to 80-byte array
    pub fn to_bytes(&self) -> [u8; 80] {
        let mut bytes = [0u8; 80];
        bytes[0..4].copy_from_slice(&self.version.to_le_bytes());
        bytes[4..36].copy_from_slice(&self.prev_block_hash);
        bytes[36..68].copy_from_slice(&self.merkle_root);
        bytes[68..72].copy_from_slice(&self.time.to_le_bytes());
        bytes[72..76].copy_from_slice(&self.bits.to_le_bytes());
        bytes[76..80].copy_from_slice(&self.nonce.to_le_bytes());
        bytes
    }

    /// Compute double SHA256 hash of the block header
    pub fn hash(&self) -> [u8; 32] {
        Sha256d::digest(&self.to_bytes())
    }

    pub fn hash_difficulty(&self) -> crate::Difficulty {
        let mut hash = self.hash();
        hash.reverse();
        crate::Target::new(hash).into()
    }

    /// Check if the block hash meets the target difficulty
    pub fn meets_target(&self, target: &crate::Target) -> bool {
        let hash = self.hash();
        target.is_valid_hash(&hash)
    }

    /// Check if the block hash meets the target difficulty
    pub fn meets_difficulty(&self, difficulty: &crate::Difficulty) -> bool {
        let hash = self.hash();
        difficulty.is_valid_hash(&hash)
    }

    pub fn from_job(
        job: &Job,
        extranonce1: &[u8],
        extranonce2: &[u8],
        version: Option<u32>,
        ntime: Option<u32>,
    ) -> Result<Self, ()> {
        let coinbase_hash =
            Self::coinbase_hash(&job.coinbase1, extranonce1, extranonce2, &job.coinbase2)?;

        let merkle_root: [u8; 32] =
            Self::merkle_hash(&coinbase_hash, job.merkle_branches.as_slice());

        Ok(Self {
            version: version.unwrap_or(job.version),
            prev_block_hash: job.prev_block_hash,
            merkle_root: merkle_root,
            time: ntime.unwrap_or(job.ntime),
            bits: job.nbits,
            nonce: 0,
        })
    }

    fn coinbase_hash(
        coinbase1: &[u8],
        extranonce1: &[u8],
        extranonce2: &[u8],
        coinbase2: &[u8],
    ) -> Result<[u8; 32], ()> {
        let mut coinbase = Vec::<u8, 512>::new();
        coinbase.extend_from_slice(coinbase1)?;
        coinbase.extend_from_slice(extranonce1)?;
        coinbase.extend_from_slice(extranonce2)?;
        coinbase.extend_from_slice(coinbase2)?;

        Ok(Sha256d::digest(&coinbase))
    }

    fn merkle_hash(coinbase_hash: &[u8; 32], merkle_branches: &[[u8; 32]]) -> [u8; 32] {
        let mut merkle_root = *coinbase_hash;

        for branch in merkle_branches {
            let mut bytes = [0u8; 64];
            bytes[..32].copy_from_slice(&merkle_root);
            bytes[32..].copy_from_slice(branch);
            merkle_root = Sha256d::digest(&bytes);
        }

        merkle_root
    }
}

impl fmt::Display for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "BlockHeader {{ version: 0x{:08x}, time: {}, bits: 0x{:08x}, nonce: {} }}",
            self.version, self.time, self.bits, self.nonce
        )
    }
}
