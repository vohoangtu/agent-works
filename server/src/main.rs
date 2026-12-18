use std::{env, net::Ipv4Addr, path::PathBuf, time::Duration};

use agent_workspace::{Config, Studio, router, with_web};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let home = PathBuf::from(env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("Thiếu HOME"))?);
    let data_dir = env_path("STUDIO_DATA_DIR", home.join(".local/share/agent-workspace"));
    let port = env::var("STUDIO_PORT")
        .unwrap_or_else(|_| "8710".into())
        .parse()?;
    let timeout = env::var("STUDIO_TIMEOUT_SECONDS")
        .unwrap_or_else(|_| "300".into())
        .parse()?;
    let review_fixes = env::var("STUDIO_REVIEW_FIXES")
        .unwrap_or_else(|_| "2".into())
        .parse()?;
    let studio = Studio::open(Config {
        data_dir: data_dir.clone(),
        attachment_root: env_path("STUDIO_ATTACHMENT_ROOT", home.clone()),
        agent_ctl: env_path("STUDIO_AGENT_CTL", home.join(".cargo/bin/agent-ctl")),
        engines_config: env_path(
            "STUDIO_ENGINES_CONFIG",
            root.join("spike/moc-0/cau-hinh/studio.toml"),
        ),
        antigravity_status: env_path(
            "STUDIO_ANTIGRAVITY_STATUS",
            root.join("spike/moc-0/dang-nhap-agy-sandbox.sh"),
        ),
        timeout: Duration::from_secs(timeout),
        review_fixes,
        port,
    })?;
    let web_dir = env_path("STUDIO_WEB_DIR", root.join("web/dist"));
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("Studio đang nghe tại http://127.0.0.1:{port}");
    println!(
        "Mã truy cập API nằm trong {}",
        data_dir.join("access-token").display()
    );
    if !web_dir.join("index.html").is_file() {
        println!("Chưa có giao diện web: chạy `npm install && npm run build` trong web/");
    }
    axum::serve(listener, with_web(router(studio), &web_dir)).await?;
    Ok(())
}

fn env_path(name: &str, default: PathBuf) -> PathBuf {
    env::var_os(name).map_or(default, PathBuf::from)
}
