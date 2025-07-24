use digest::generic_array::GenericArray;
use digest::typenum::Unsigned;
use digest::{Digest, FixedOutput, FixedOutputReset, OutputSizeUser, Reset, Update};
use sha2::Sha256;

/// SHA256d (double SHA256) hasher
#[derive(Clone)]
pub struct Sha256d {
    inner: Sha256,
}

impl Default for Sha256d {
    fn default() -> Self {
        Self {
            inner: Sha256::new(),
        }
    }
}

impl Sha256d {
    /// Create a new SHA256d hasher
    pub fn new() -> Self {
        Self::default()
    }

    /// Compute SHA256d hash of data
    pub fn digest(data: impl AsRef<[u8]>) -> [u8; 32] {
        let first = Sha256::digest(data.as_ref());
        let second = Sha256::digest(&first);
        second.into()
    }
}

impl OutputSizeUser for Sha256d {
    type OutputSize = <Sha256 as OutputSizeUser>::OutputSize;
}

impl Update for Sha256d {
    fn update(&mut self, data: &[u8]) {
        Update::update(&mut self.inner, data);
    }
}

impl FixedOutput for Sha256d {
    fn finalize_into(self, out: &mut GenericArray<u8, Self::OutputSize>) {
        let first = self.inner.finalize();
        let second = Sha256::digest(&first);
        out.copy_from_slice(&second);
    }
}

impl FixedOutputReset for Sha256d {
    fn finalize_into_reset(&mut self, out: &mut GenericArray<u8, Self::OutputSize>) {
        let first = self.inner.finalize_reset();
        let second = Sha256::digest(&first);
        out.copy_from_slice(&second);
    }
}

impl Reset for Sha256d {
    fn reset(&mut self) {
        Reset::reset(&mut self.inner);
    }
}

impl Digest for Sha256d {
    fn new() -> Self {
        Self::default()
    }

    fn new_with_prefix(data: impl AsRef<[u8]>) -> Self {
        let mut hasher = Self::new();
        Update::update(&mut hasher, data.as_ref());
        hasher
    }

    fn chain_update(mut self, data: impl AsRef<[u8]>) -> Self {
        Update::update(&mut self, data.as_ref());
        self
    }

    fn update(&mut self, data: impl AsRef<[u8]>) {
        Update::update(self, data.as_ref());
    }

    fn reset(&mut self) {
        Reset::reset(self);
    }

    fn finalize(self) -> GenericArray<u8, Self::OutputSize> {
        let mut out = GenericArray::default();
        FixedOutput::finalize_into(self, &mut out);
        out
    }

    fn finalize_into(self, out: &mut GenericArray<u8, Self::OutputSize>) {
        <Self as FixedOutput>::finalize_into(self, out)
    }

    fn finalize_into_reset(&mut self, out: &mut GenericArray<u8, Self::OutputSize>) {
        <Self as FixedOutputReset>::finalize_into_reset(self, out)
    }

    fn finalize_reset(&mut self) -> GenericArray<u8, Self::OutputSize> {
        let mut out = GenericArray::default();
        FixedOutputReset::finalize_into_reset(self, &mut out);
        out
    }

    fn output_size() -> usize {
        <Self::OutputSize as Unsigned>::USIZE
    }

    fn digest(data: impl AsRef<[u8]>) -> GenericArray<u8, Self::OutputSize> {
        let first = Sha256::digest(data.as_ref());
        Sha256::digest(&first)
    }
}
