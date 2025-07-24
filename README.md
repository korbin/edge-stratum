# edge-stratum

Async Stratum v1 client implementation for no_std environments, part of the edge-net ecosystem.

## Features

- `no_std` compatible with optional heap allocation
- Async I/O using `embedded-io-async` traits
- Zero-copy message parsing where possible
- Support for Stratum v1 extensions (version rolling, minimum difficulty)
- Configurable buffer sizes via const generics
- Compatible with edge-net ecosystem

## Usage

```rust
use edge_stratum::{io::Client, Extensions};

// Create client
let mut client = Client::<_, 4096, 1024>::new(
    connection,
    "username.worker",
    Some("password"),
)?;

// Configure (optional)
let extensions = Extensions {
    version_rolling: Some(VersionRolling {
        mask: 0x1fffe000,
        min_bit_count: 16,
    }),
    minimum_difficulty: Some(1),
    subscribe_extranonce: None,
};
client.configure(&extensions).await?;

// Subscribe and authorize
client.subscribe("edge-stratum/0.1.0", None).await?;
client.authorize().await?;

// Poll for work
while let Some(message) = client.poll().await? {
    match message {
        Message::NewJob(work) => {
            // Start mining
        }
        Message::ShareAccepted => {
            // Share was accepted
        }
        _ => {}
    }
}
```

## Example

Run the example client:

```bash
STRATUM_USER=your_username.worker STRATUM_PASS=x cargo run --example client
```

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.