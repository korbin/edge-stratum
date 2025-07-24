macro_rules! info {
    ($($arg:tt)*) => {
        #[cfg(feature = "log")]
        log::info!($($arg)*);

        #[cfg(feature = "defmt")]
        defmt::info!($($arg)*);

        #[cfg(not(any(feature = "log", feature = "defmt")))]
        {
            let _ = ($($arg)*);
        }
    };
}

macro_rules! debug {
    ($($arg:tt)*) => {
        #[cfg(feature = "log")]
        log::debug!($($arg)*);

        #[cfg(feature = "defmt")]
        defmt::debug!($($arg)*);

        #[cfg(not(any(feature = "log", feature = "defmt")))]
        {
            let _ = ($($arg)*);
        }
    };
}

macro_rules! warn {
    ($($arg:tt)*) => {
        #[cfg(feature = "log")]
        log::warn!($($arg)*);

        #[cfg(feature = "defmt")]
        defmt::warn!($($arg)*);

        #[cfg(not(any(feature = "log", feature = "defmt")))]
        {
            let _ = ($($arg)*);
        }
    };
}

macro_rules! error {
    ($($arg:tt)*) => {
        #[cfg(feature = "log")]
        log::error!($($arg)*);

        #[cfg(feature = "defmt")]
        defmt::error!($($arg)*);

        #[cfg(not(any(feature = "log", feature = "defmt")))]
        {
            let _ = ($($arg)*);
        }
    };
}
