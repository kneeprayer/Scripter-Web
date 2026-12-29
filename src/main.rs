//! Scripter standalone web server binary.
#![forbid(unsafe_code)]

use std::process::ExitCode;

use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

fn main() -> ExitCode {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build();
    let done = match runtime {
        Ok(rt) => rt.block_on(run()),
        Err(err) => Err(err.into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("scripter: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = match std::env::var("SCRIPTER_PORT") {
        Ok(p) => p.parse()?,
        Err(_) => 3100,
    };
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    println!("Scripter running at http://127.0.0.1:{port}");

    axum::serve(listener, scripter_web::router())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    scripter_web::shutdown().await;
    Ok(())
}

async fn shutdown_signal() {
    let mut term = signal(SignalKind::terminate()).ok();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = async {
            if let Some(ref mut s) = term {
                s.recv().await;
            } else {
                std::future::pending::<()>().await;
            }
        } => {}
    }
}
