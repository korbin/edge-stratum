use std::env;
use std::time::Duration;

use edge_nal::TcpConnect;
use edge_stratum::{io::Client, Extensions, Message, VersionRolling};
use tokio::time::sleep;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::init();

    let pool =
        env::var("STRATUM_POOL").unwrap_or_else(|_| "eu.stratum.slushpool.com:3333".to_string());
    let username = env::var("STRATUM_USER").unwrap_or_else(|_| {
        eprintln!("Please set STRATUM_USER environment variable");
        std::process::exit(1);
    });
    let password = env::var("STRATUM_PASS").ok();

    println!("Connecting to {}...", pool);

    let stack = edge_nal_std::Stack::new();
    let mut conn = stack.connect(pool.parse()?).await?;

    let mut client = Client::<_, 4096, 1024>::new(&mut conn, &username, password.as_deref())?;

    // Configure extensions
    let extensions = Extensions {
        version_rolling: Some(VersionRolling {
            mask: 0x1fffe000,
            min_bit_count: 16,
        }),
        minimum_difficulty: Some(1),
        subscribe_extranonce: None,
    };

    match client.configure(&extensions).await {
        Ok(result) => {
            println!("Configure result:");
            println!("  Version rolling: {:?}", result.version_rolling);
            println!("  Version mask: {:?}", result.version_rolling_mask);
            println!("  Minimum difficulty: {:?}", result.minimum_difficulty);
        }
        Err(e) => {
            println!("Configure failed (optional): {:?}", e);
        }
    }

    // Subscribe
    let subscribe_result = client.subscribe("edge-stratum/0.1.0", None).await?;
    println!("Subscribed:");
    println!("  Session ID: {:?}", subscribe_result.session_id);
    println!("  Extranonce1: {:02x?}", subscribe_result.extranonce1);
    println!("  Extranonce2 size: {}", subscribe_result.extranonce2_size);

    // Authorize
    let authorized = client.authorize().await?;
    if !authorized {
        eprintln!("Authorization failed!");
        return Ok(());
    }
    println!("Authorized successfully");

    // Example: Suggest a difficulty level
    println!("Suggesting difficulty of 2.0...");
    match client.suggest_difficulty(2.0).await {
        Ok(accepted) => {
            if accepted {
                println!("Difficulty suggestion accepted!");
            } else {
                println!("Difficulty suggestion rejected");
            }
        }
        Err(e) => {
            println!("Failed to suggest difficulty: {:?}", e);
        }
    }

    // Main mining loop
    println!("Waiting for work...");
    loop {
        // Poll for messages with timeout
        match tokio::time::timeout(Duration::from_secs(30), client.poll()).await {
            Ok(Ok(Some(message))) => {
                match message {
                    Message::NewJob(job) => {
                        println!("New job: {}", job.job_id);
                        println!("  Version: 0x{:08x}", job.version);
                        println!("  Difficulty: {}", client.difficulty());

                        // Example: Build a job with specific extranonce2
                        let extranonce2 = vec![0u8; subscribe_result.extranonce2_size];
                        match client.build_work(&extranonce2, None, None).await {
                            Ok(work) => {
                                println!(
                                    "Built job with merkle root: {:02x?}",
                                    work.header.merkle_root
                                );

                                // In a real miner, you would start hashing here
                                // For demo, just submit a fake share
                                println!("Submitting test share...");
                                let share_id = client
                                    .submit_share(
                                        &work.id,
                                        &extranonce2,
                                        work.header.time,
                                        0x12345678,
                                        None,
                                    )
                                    .await?;
                                println!("Submitted share with ID: {}", share_id);
                            }
                            Err(e) => eprintln!("Failed to build job: {:?}", e),
                        }
                    }
                    Message::ShareAccepted => {
                        println!("Share accepted!");
                    }
                    Message::ShareRejected { code, reason } => {
                        println!("Share rejected: {} (code {})", reason, code);
                    }
                    Message::SetDifficulty(diff) => {
                        println!("Difficulty changed to: {}", diff);
                    }
                    Message::SetVersionMask(mask) => {
                        println!("Version mask set to: 0x{:08x}", mask);
                    }
                    _ => {
                        println!("Received message: {:?}", message);
                    }
                }
            }
            Ok(Ok(None)) => {
                // No message
            }
            Ok(Err(e)) => {
                eprintln!("Error polling: {:?}", e);
                break;
            }
            Err(_) => {
                println!("Timeout waiting for messages");
                // In a real implementation, you might want to send a ping or reconnect
            }
        }

        // Small delay to avoid busy loop
        sleep(Duration::from_millis(100)).await;
    }

    Ok(())
}
