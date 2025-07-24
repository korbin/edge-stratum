use core::cmp::Ordering;
use core::fmt;

/// Mining difficulty value
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Difficulty(pub f64);

impl Difficulty {
    /// Create a new difficulty value
    pub const fn new(value: f64) -> Self {
        Self(value)
    }

    /// Get the raw difficulty value
    pub const fn value(&self) -> f64 {
        self.0
    }

    /// Convert to target representation (32 bytes)
    pub fn to_target(&self) -> Target {
        if self.0 <= 0.0 {
            return Target([0xff; 32]);
        }
        let mut target = [0u8; 32];
        let divisor = self.0;
        let mut carry = 0u64;
        for i in 0..32 {
            let dividend = carry * 256 + PDIFF1[i] as u64;
            target[i] = (dividend / divisor as u64) as u8;
            carry = dividend % divisor as u64;
        }
        Target(target)
    }

    /// Check if a hash meets this difficulty
    pub fn is_valid_hash(&self, hash: &[u8; 32]) -> bool {
        Target::from(*self).is_valid_hash(hash)
    }

    /// Calculate the expected number of hashes required to find a valid block
    /// Returns the probabilistic number of hashes needed
    pub fn num_hashes(&self) -> u64 {
        // For difficulty, we need to convert to target first
        let target = self.to_target();
        target.num_hashes()
    }

    /// Format the hashrate with n decimal digits
    /// Returns a human-readable string like "100 EH/s", "1000 PH/s", etc.
    /// Assumes Bitcoin's 10-minute block time (600 seconds)
    pub fn format_hashrate(&self, n: usize) -> heapless::String<32> {
        use core::fmt::Write;
        use heapless::String;

        // Hashrate = difficulty * 2^32 / 600 seconds (Bitcoin's target block time)
        let hashrate = self.0 * 4_294_967_296.0 / 600.0;

        // Define magnitude suffixes
        const MAGNITUDES: &[(f64, &str)] = &[
            (1e18, "EH/s"), // Exahash
            (1e15, "PH/s"), // Petahash
            (1e12, "TH/s"), // Terahash
            (1e9, "GH/s"),  // Gigahash
            (1e6, "MH/s"),  // Megahash
            (1e3, "KH/s"),  // Kilohash
            (1.0, "H/s"),   // Hash
        ];

        // Find appropriate magnitude
        for &(magnitude, suffix) in MAGNITUDES {
            if hashrate >= magnitude {
                let value = hashrate / magnitude;
                let mut result = String::<32>::new();

                if n == 0 {
                    // No decimal places
                    let _ = write!(&mut result, "{} {}", value as u64, suffix);
                } else {
                    // Format with n decimal places
                    let factor = 10_u64.pow(n as u32) as f64;
                    let scaled = libm::round(value * factor);
                    let whole = (scaled / factor) as u64;
                    let frac = (scaled as u64) % (factor as u64);

                    let _ = write!(
                        &mut result,
                        "{}.{:0width$} {}",
                        whole,
                        frac,
                        suffix,
                        width = n
                    );
                }

                return result;
            }
        }

        // Fallback for very small values
        let mut result = String::<32>::new();
        if n == 0 {
            let _ = write!(&mut result, "{} H/s", hashrate as u64);
        } else {
            let factor = 10_u64.pow(n as u32) as f64;
            let scaled = libm::round(hashrate * factor);
            let whole = (scaled / factor) as u64;
            let frac = (scaled as u64) % (factor as u64);
            let _ = write!(&mut result, "{}.{:0width$} H/s", whole, frac, width = n);
        }
        result
    }
}

impl fmt::Display for Difficulty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<f64> for Difficulty {
    fn from(value: f64) -> Self {
        Self(value)
    }
}

/// Mining target (256-bit value)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Target(pub [u8; 32]);

pub const PDIFF1: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];
pub const BDIFF1: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

impl Target {
    /// Create a new target from bytes
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Get the target bytes
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Check if a hash meets this target
    pub fn is_valid_hash(&self, hash: &[u8; 32]) -> bool {
        let hash_target = Target(*hash);
        hash_target.cmp(self) == Ordering::Less
    }

    pub fn to_difficulty(&self) -> Difficulty {
        // Calculate difficulty as the ratio of PDIFF1 to target
        // Use first 16 bytes for approximation to avoid overflow
        let pdiff1_value = u128::from_be_bytes(PDIFF1[0..16].try_into().unwrap());
        let target_value = u128::from_be_bytes(self.0[0..16].try_into().unwrap());

        if target_value == 0 {
            return Difficulty(f64::INFINITY);
        }

        let difficulty = pdiff1_value as f64 / target_value as f64;
        Difficulty(difficulty.max(0.0))
    }

    /// Calculate the expected number of hashes required to find a valid block
    /// Returns the probabilistic number of hashes needed
    pub fn num_hashes(&self) -> u64 {
        let target = u64::from_be_bytes(self.0[0..8].try_into().unwrap());

        2u64.pow(target.leading_zeros())
    }

    /// Format the hashrate with n decimal digits
    /// Returns a human-readable string like "100 EH/s", "1000 PH/s", etc.
    pub fn format_hashrate(&self, n: usize) -> heapless::String<32> {
        self.to_difficulty().format_hashrate(n)
    }
}

impl Ord for Target {
    fn cmp(&self, other: &Self) -> Ordering {
        // Big endian bytewise comparison
        for i in 0..32 {
            match self.0[i].cmp(&other.0[i]) {
                Ordering::Equal => continue,
                ordering => return ordering,
            }
        }
        Ordering::Equal
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in &self.0 {
            write!(f, "{:02x}", byte)?;
        }
        Ok(())
    }
}

impl From<Difficulty> for Target {
    fn from(difficulty: Difficulty) -> Self {
        difficulty.to_target()
    }
}

impl From<Target> for Difficulty {
    fn from(target: Target) -> Self {
        target.to_difficulty()
    }
}

impl From<[u8; 32]> for Target {
    fn from(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl From<f64> for Target {
    fn from(difficulty: f64) -> Self {
        Difficulty::from(difficulty).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_num_hashes() {
        // Target of [0xff; 32] should return 0 or 1 hashes
        let easy_target = Target([0xff; 32]);
        assert!(easy_target.num_hashes() <= 1);

        // Target of [00,00,00,00,ff...] should be worth ~4.2 billion hashes
        let mut medium_target = [0xff; 32];
        medium_target[0] = 0x00;
        medium_target[1] = 0x00;
        medium_target[2] = 0x00;
        medium_target[3] = 0x00;
        let target = Target(medium_target);
        let hashes = target.num_hashes();
        // Should be approximately 2^32 = 4,294,967,296
        assert!(hashes > 4_000_000_000);
        assert!(hashes < 5_000_000_000);

        // Very difficult target (many leading zeros)
        let mut hard_target = [0x00; 32];
        hard_target[8] = 0xff;
        let target = Target(hard_target);
        assert_eq!(target.num_hashes(), u64::MAX); // Should overflow to MAX

        // Test difficulty conversion
        let diff = Difficulty::new(1.0);
        let num_hashes = diff.num_hashes();
        // Difficulty 1 should be approximately 2^32 hashes
        assert!(num_hashes > 4_000_000_000);
        assert!(num_hashes < 5_000_000_000);
    }
}
