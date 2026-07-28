use std::{env, error::Error, process::Command};

use clap::{Parser, Subcommand};
use reqwest::{StatusCode, blocking::Client, header::AUTHORIZATION};
use serde::Deserialize;
use url::Url;

#[derive(Parser)]
#[command(about = "A focused Forgejo pull request CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print the authenticated Forgejo user's name
    Ping,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    match Cli::parse().command {
        Commands::Ping => ping(),
    }
}

fn ping() -> Result<(), Box<dyn Error>> {
    let token = env::var("FORGEJO_TOKEN").map_err(|_| "FORGEJO_TOKEN is not set")?;
    if token.is_empty() {
        return Err("FORGEJO_TOKEN is empty".into());
    }

    let base_url = forgejo_base_url(&origin_url()?)?;
    let api_url = base_url.join("api/v1/user")?;
    let response = Client::new()
        .get(api_url.clone())
        .header(AUTHORIZATION, format!("token {token}"))
        .send()?;

    if !response.status().is_success() {
        return Err(http_error(response.status(), &api_url).into());
    }

    let user: User = response.json().map_err(|_| {
        format!(
            "{} returned an unexpected response; the remote host may not be a Forgejo instance",
            api_url
        )
    })?;
    println!("{}", user.login);
    Ok(())
}

fn origin_url() -> Result<String, Box<dyn Error>> {
    let output = Command::new("git")
        .args(["config", "--get", "remote.origin.url"])
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;

    if !output.status.success() {
        return Err("could not determine remote.origin.url; run this command inside a Git repository with an origin remote".into());
    }

    String::from_utf8(output.stdout)
        .map(|url| url.trim().to_owned())
        .map_err(|_| "remote.origin.url is not valid UTF-8".into())
}

fn forgejo_base_url(remote: &str) -> Result<Url, Box<dyn Error>> {
    let mut url = match Url::parse(remote) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => url,
        Ok(url) if url.scheme() == "ssh" => {
            let host = url.host_str().ok_or("SSH origin URL has no host")?;
            Url::parse(&format!("https://{host}"))?
        }
        Ok(_) => return Err("origin remote must use HTTP(S), SSH, or SCP-style SSH".into()),
        Err(_) => {
            let (host, _) = remote
                .split_once(':')
                .ok_or("origin remote is not a supported URL")?;
            let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
            Url::parse(&format!("https://{host}"))?
        }
    };

    url.set_path("/");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

fn http_error(status: StatusCode, api_url: &Url) -> String {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            format!("authentication failed for {api_url}; check FORGEJO_TOKEN")
        }
        StatusCode::NOT_FOUND => {
            format!("{api_url} was not found; the remote host may not be a Forgejo instance")
        }
        _ => format!("{api_url} returned HTTP {status}"),
    }
}

#[cfg(test)]
mod tests {
    use super::forgejo_base_url;

    #[test]
    fn extracts_host_from_common_origin_urls() {
        for remote in [
            "https://forge.example.com/owner/repo.git",
            "ssh://git@forge.example.com/owner/repo.git",
            "git@forge.example.com:owner/repo.git",
        ] {
            assert_eq!(
                forgejo_base_url(remote).unwrap().as_str(),
                "https://forge.example.com/"
            );
        }
    }
}
