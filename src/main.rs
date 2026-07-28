use std::{path::PathBuf, process::Command};

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Parser, Subcommand};
use reqwest::{Client, multipart};
use serde::{Deserialize, Serialize};

#[derive(Parser)]
#[command(about = "A focused Forgejo pull request CLI")]
struct Cli {
    /// Forgejo hostname. Defaults to the hostname of the origin remote.
    #[arg(long, env = "FORGE_HOST", hide_env_values = true)]
    host: Option<String>,

    /// Forgejo API token. Defaults to FORGEJO_TOKEN.
    #[arg(long, env = "FORGEJO_TOKEN", hide_env_values = true)]
    token: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Work with pull requests.
    Pr {
        #[command(subcommand)]
        command: PrCommands,
    },
}

#[derive(Subcommand)]
enum PrCommands {
    /// Add a comment, optionally uploading images and embedding them as Markdown.
    Comment(CommentArgs),
}

#[derive(Args)]
struct CommentArgs {
    /// Pull request number.
    number: u64,

    /// Comment text. Omit this when commenting with images only.
    #[arg(short, long, default_value = "")]
    body: String,

    /// Image file to upload and embed. May be passed multiple times.
    #[arg(short, long = "image")]
    images: Vec<PathBuf>,
}

#[derive(Deserialize)]
struct Attachment {
    name: String,
    download_url: String,
}

#[derive(Serialize)]
struct NewComment<'a> {
    body: &'a str,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let token = cli.token.context("set FORGEJO_TOKEN or pass --token")?;
    let repo = Repository::from_origin()?;
    let host = cli.host.unwrap_or(repo.host.clone());
    let api = Api::new(host, token);

    match cli.command {
        Commands::Pr {
            command: PrCommands::Comment(args),
        } => comment(&api, &repo, args).await,
    }
}

async fn comment(api: &Api, repo: &Repository, args: CommentArgs) -> Result<()> {
    let mut body = args.body.trim().to_owned();

    for image in args.images {
        let attachment = api.upload_image(repo, args.number, &image).await?;
        if !body.is_empty() {
            body.push_str("\n\n");
        }
        body.push_str(&format!(
            "![{}]({})",
            attachment.name, attachment.download_url
        ));
    }

    if body.is_empty() {
        bail!("provide --body, at least one --image, or both");
    }

    api.create_comment(repo, args.number, &body).await?;
    println!("Commented on {}/{}#{}", repo.owner, repo.name, args.number);
    Ok(())
}

struct Api {
    base_url: String,
    token: String,
    client: Client,
}

impl Api {
    fn new(host: String, token: String) -> Self {
        let host = host.trim_end_matches('/');
        let base_url = if host.starts_with("http://") || host.starts_with("https://") {
            host.to_owned()
        } else {
            format!("https://{host}")
        };
        Self {
            base_url,
            token,
            client: Client::new(),
        }
    }

    async fn upload_image(
        &self,
        repo: &Repository,
        number: u64,
        path: &PathBuf,
    ) -> Result<Attachment> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("image path must have a UTF-8 file name")?
            .to_owned();
        let bytes = tokio::fs::read(path)
            .await
            .with_context(|| format!("could not read {}", path.display()))?;
        let part = multipart::Part::bytes(bytes).file_name(filename);
        let form = multipart::Form::new().part("attachment", part);
        let response = self
            .client
            .post(self.endpoint(repo, number, "assets"))
            .bearer_auth(&self.token)
            .multipart(form)
            .send()
            .await?
            .error_for_status()?;
        response
            .json()
            .await
            .context("Forgejo returned an invalid attachment response")
    }

    async fn create_comment(&self, repo: &Repository, number: u64, body: &str) -> Result<()> {
        self.client
            .post(self.endpoint(repo, number, "comments"))
            .bearer_auth(&self.token)
            .json(&NewComment { body })
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    fn endpoint(&self, repo: &Repository, number: u64, resource: &str) -> String {
        format!(
            "{}/api/v1/repos/{}/{}/issues/{number}/{resource}",
            self.base_url, repo.owner, repo.name
        )
    }
}

struct Repository {
    host: String,
    owner: String,
    name: String,
}

impl Repository {
    fn from_origin() -> Result<Self> {
        let output = Command::new("git")
            .args(["remote", "get-url", "origin"])
            .output()
            .context("failed to run git")?;
        if !output.status.success() {
            bail!("could not read the origin remote; run this command in a Git repository")
        }
        let remote = String::from_utf8(output.stdout)?.trim().to_owned();
        parse_remote(&remote).ok_or_else(|| anyhow!("could not parse origin remote: {remote}"))
    }
}

fn parse_remote(remote: &str) -> Option<Repository> {
    let path = if let Some((host, path)) = remote
        .strip_prefix("git@")
        .and_then(|value| value.split_once(':'))
    {
        return repository_from_path(host, path);
    } else if let Some(value) = remote
        .strip_prefix("https://")
        .or_else(|| remote.strip_prefix("http://"))
    {
        value
    } else {
        return None;
    };
    let (host, path) = path.split_once('/')?;
    repository_from_path(host, path)
}

fn repository_from_path(host: &str, path: &str) -> Option<Repository> {
    let mut segments = path
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .split('/');
    Some(Repository {
        host: host.to_owned(),
        owner: segments.next()?.to_owned(),
        name: segments.next()?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_remote;

    #[test]
    fn parses_ssh_remote() {
        let repo = parse_remote("git@git.example.com:owner/project.git").unwrap();
        assert_eq!(repo.host, "git.example.com");
        assert_eq!(repo.owner, "owner");
        assert_eq!(repo.name, "project");
    }

    #[test]
    fn parses_https_remote() {
        let repo = parse_remote("https://git.example.com/owner/project.git").unwrap();
        assert_eq!(repo.host, "git.example.com");
        assert_eq!(repo.owner, "owner");
        assert_eq!(repo.name, "project");
    }
}
