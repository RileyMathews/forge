use std::{env, error::Error, fs, path::PathBuf, process::Command};

use clap::{ArgGroup, Parser, Subcommand, ValueEnum};
use reqwest::{
    StatusCode,
    blocking::{Client, RequestBuilder, Response},
    header::AUTHORIZATION,
};
use serde::{Deserialize, Serialize};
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
    /// Work with pull requests
    Pr {
        #[command(subcommand)]
        command: PrCommands,
    },
}

#[derive(Subcommand)]
enum PrCommands {
    /// View a pull request
    View { number: u64 },
    /// Create a pull request
    Create {
        #[arg(long)]
        title: String,
        /// Path to a Markdown file containing the pull request body
        #[arg(long, value_name = "MARKDOWN_FILE")]
        body: PathBuf,
        #[arg(long, default_value = "main")]
        base: String,
        /// Head branch (defaults to the current branch)
        #[arg(long)]
        head: Option<String>,
    },
    /// Merge a pull request
    Merge {
        number: u64,
        #[arg(long, value_enum, default_value_t = MergeMethod::Merge)]
        method: MergeMethod,
    },
    /// Edit a pull request's title or body
    #[command(group(
        ArgGroup::new("changes")
            .required(true)
            .multiple(true)
            .args(["title", "body"])
    ))]
    Edit {
        number: u64,
        #[arg(long)]
        title: Option<String>,
        /// Path to a Markdown file containing the pull request body
        #[arg(long, value_name = "MARKDOWN_FILE")]
        body: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum MergeMethod {
    Merge,
    Rebase,
    RebaseMerge,
    Squash,
    FastForwardOnly,
}

impl MergeMethod {
    fn api_value(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::RebaseMerge => "rebase-merge",
            Self::Squash => "squash",
            Self::FastForwardOnly => "fast-forward-only",
        }
    }
}

#[derive(Deserialize)]
struct User {
    login: String,
}

#[derive(Deserialize)]
struct BranchInfo {
    #[serde(rename = "ref")]
    name: String,
}

#[derive(Deserialize)]
struct PullRequest {
    number: u64,
    title: String,
    state: String,
    body: String,
    html_url: String,
    user: User,
    base: BranchInfo,
    head: BranchInfo,
}

#[derive(Serialize)]
struct CreatePullRequest<'a> {
    title: &'a str,
    body: &'a str,
    base: &'a str,
    head: &'a str,
}

#[derive(Serialize)]
struct EditPullRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<&'a str>,
}

#[derive(Serialize)]
struct MergePullRequest<'a> {
    #[serde(rename = "Do")]
    method: &'a str,
}

struct Repository {
    base_url: Url,
    owner: String,
    name: String,
}

struct Api {
    client: Client,
    token: String,
    repository: Repository,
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
        Commands::Pr { command } => match command {
            PrCommands::View { number } => view_pull_request(number),
            PrCommands::Create {
                title,
                body,
                base,
                head,
            } => create_pull_request(&title, &body, &base, head),
            PrCommands::Merge { number, method } => merge_pull_request(number, method),
            PrCommands::Edit {
                number,
                title,
                body,
            } => edit_pull_request(number, title.as_deref(), body.as_ref()),
        },
    }
}

fn ping() -> Result<(), Box<dyn Error>> {
    let api = Api::from_environment()?;
    let api_url = api.repository.base_url.join("api/v1/user")?;
    let response = api.send(api.client.get(api_url.clone()), &api_url)?;
    let user: User = parse_json(response, &api_url)?;
    println!("{}", user.login);
    Ok(())
}

fn view_pull_request(number: u64) -> Result<(), Box<dyn Error>> {
    let api = Api::from_environment()?;
    let api_url = api.pull_request_url(number)?;
    let response = api.send(api.client.get(api_url.clone()), &api_url)?;
    let pull: PullRequest = parse_json(response, &api_url)?;

    println!("#{} {}", pull.number, pull.title);
    println!("{} by {}", pull.state, pull.user.login);
    println!("{} -> {}", pull.head.name, pull.base.name);
    println!("{}", pull.html_url);
    if !pull.body.is_empty() {
        println!("\n{}", pull.body);
    }
    Ok(())
}

fn create_pull_request(
    title: &str,
    body_path: &PathBuf,
    base: &str,
    head: Option<String>,
) -> Result<(), Box<dyn Error>> {
    let body = read_body(body_path)?;
    let head = match head {
        Some(head) => head,
        None => current_branch()?,
    };
    let api = Api::from_environment()?;
    let api_url = api.pull_requests_url()?;
    let request = CreatePullRequest {
        title,
        body: &body,
        base,
        head: &head,
    };
    let response = api.send(api.client.post(api_url.clone()).json(&request), &api_url)?;
    let pull: PullRequest = parse_json(response, &api_url)?;
    println!("{}", pull.html_url);
    Ok(())
}

fn edit_pull_request(
    number: u64,
    title: Option<&str>,
    body_path: Option<&PathBuf>,
) -> Result<(), Box<dyn Error>> {
    let body = body_path.map(read_body).transpose()?;
    let api = Api::from_environment()?;
    let api_url = api.pull_request_url(number)?;
    let request = EditPullRequest {
        title,
        body: body.as_deref(),
    };
    let response = api.send(api.client.patch(api_url.clone()).json(&request), &api_url)?;
    let pull: PullRequest = parse_json(response, &api_url)?;
    println!("{}", pull.html_url);
    Ok(())
}

fn merge_pull_request(number: u64, method: MergeMethod) -> Result<(), Box<dyn Error>> {
    let api = Api::from_environment()?;
    let api_url = api.pull_request_merge_url(number)?;
    let request = MergePullRequest {
        method: method.api_value(),
    };
    api.send(api.client.post(api_url.clone()).json(&request), &api_url)?;
    println!("Merged pull request #{number}");
    Ok(())
}

impl Api {
    fn from_environment() -> Result<Self, Box<dyn Error>> {
        let token = env::var("FORGEJO_TOKEN").map_err(|_| "FORGEJO_TOKEN is not set")?;
        if token.is_empty() {
            return Err("FORGEJO_TOKEN is empty".into());
        }

        Ok(Self {
            client: Client::new(),
            token,
            repository: repository_from_origin(&origin_url()?)?,
        })
    }

    fn pull_requests_url(&self) -> Result<Url, Box<dyn Error>> {
        Ok(self.repository.base_url.join(&format!(
            "api/v1/repos/{}/{}/pulls",
            self.repository.owner, self.repository.name
        ))?)
    }

    fn pull_request_url(&self, number: u64) -> Result<Url, Box<dyn Error>> {
        Ok(self.repository.base_url.join(&format!(
            "api/v1/repos/{}/{}/pulls/{number}",
            self.repository.owner, self.repository.name
        ))?)
    }

    fn pull_request_merge_url(&self, number: u64) -> Result<Url, Box<dyn Error>> {
        Ok(self.repository.base_url.join(&format!(
            "api/v1/repos/{}/{}/pulls/{number}/merge",
            self.repository.owner, self.repository.name
        ))?)
    }

    fn send(&self, request: RequestBuilder, api_url: &Url) -> Result<Response, Box<dyn Error>> {
        let response = request
            .header(AUTHORIZATION, format!("token {}", self.token))
            .send()?;
        if !response.status().is_success() {
            return Err(http_error(response.status(), api_url).into());
        }
        Ok(response)
    }
}

fn parse_json<T: for<'de> Deserialize<'de>>(
    response: Response,
    api_url: &Url,
) -> Result<T, Box<dyn Error>> {
    response.json().map_err(|_| {
        format!(
            "{} returned an unexpected response; the remote host may not be a Forgejo instance",
            api_url
        )
        .into()
    })
}

fn read_body(path: &PathBuf) -> Result<String, Box<dyn Error>> {
    fs::read_to_string(path)
        .map_err(|error| format!("could not read body file {}: {error}", path.display()).into())
}

fn current_branch() -> Result<String, Box<dyn Error>> {
    let output = Command::new("git")
        .args(["branch", "--show-current"])
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    let branch = String::from_utf8(output.stdout)
        .map_err(|_| "current branch is not valid UTF-8")?
        .trim()
        .to_owned();
    if !output.status.success() || branch.is_empty() {
        return Err("could not determine the current branch; pass --head explicitly".into());
    }
    Ok(branch)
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

fn repository_from_origin(remote: &str) -> Result<Repository, Box<dyn Error>> {
    let (mut base_url, path) = match Url::parse(remote) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => {
            let path = url.path().to_owned();
            (url, path)
        }
        Ok(url) if url.scheme() == "ssh" => {
            let host = url.host_str().ok_or("SSH origin URL has no host")?;
            (
                Url::parse(&format!("https://{host}"))?,
                url.path().to_owned(),
            )
        }
        Ok(_) => return Err("origin remote must use HTTP(S), SSH, or SCP-style SSH".into()),
        Err(_) => {
            let (host, path) = remote
                .split_once(':')
                .ok_or("origin remote is not a supported URL")?;
            let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
            (Url::parse(&format!("https://{host}"))?, path.to_owned())
        }
    };

    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    if parts.len() != 2 || parts.iter().any(|part| part.is_empty()) {
        return Err("origin remote path must identify an owner and repository".into());
    }

    base_url.set_path("/");
    base_url.set_query(None);
    base_url.set_fragment(None);
    Ok(Repository {
        base_url,
        owner: parts[0].to_owned(),
        name: parts[1].strip_suffix(".git").unwrap_or(parts[1]).to_owned(),
    })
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
    use clap::Parser;

    use super::{Cli, repository_from_origin};

    #[test]
    fn extracts_host_from_common_origin_urls() {
        for remote in [
            "https://forge.example.com/owner/repo.git",
            "ssh://git@forge.example.com/owner/repo.git",
            "git@forge.example.com:owner/repo.git",
        ] {
            let repository = repository_from_origin(remote).unwrap();
            assert_eq!(repository.base_url.as_str(), "https://forge.example.com/");
            assert_eq!(repository.owner, "owner");
            assert_eq!(repository.name, "repo");
        }
    }

    #[test]
    fn create_requires_a_body_file() {
        assert!(Cli::try_parse_from(["forge", "pr", "create", "--title", "A PR"]).is_err());
    }

    #[test]
    fn edit_requires_a_change() {
        assert!(Cli::try_parse_from(["forge", "pr", "edit", "1"]).is_err());
        assert!(Cli::try_parse_from(["forge", "pr", "edit", "1", "--title", "New title"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "forge",
                "pr",
                "edit",
                "1",
                "--title",
                "New title",
                "--body",
                "pr.md",
            ])
            .is_ok()
        );
    }
}
