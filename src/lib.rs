//! Loopback-only Ollama client and in-memory conversations.
pub mod diagnostics;
pub mod edit;
pub mod plan;
pub mod review;
pub mod sessions;
pub mod tasks;
use serde::{Deserialize, Serialize};
use std::{error::Error, time::Duration};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
struct Catalog {
    models: Vec<Model>,
}
#[derive(Deserialize)]
struct Model {
    name: String,
    remote_model: Option<String>,
    remote_host: Option<String>,
}
impl Model {
    fn local(&self) -> bool {
        self.remote_host.as_deref().unwrap_or_default().is_empty()
            && self.remote_model.as_deref().unwrap_or_default().is_empty()
            && !self.name.to_ascii_lowercase().contains("cloud")
    }
}

#[derive(Serialize, Deserialize)]
struct Message {
    role: String,
    content: String,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Frame {
    Error { error: String },
    Reply { done: bool, message: Message },
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(180))
        .build()?)
}

fn run<T>(f: impl Future<Output = Result<T>>) -> Result<T> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err("Run synchronous VictorCore calls outside Tokio or use spawn_blocking".into());
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(f)
}

pub struct Ollama {
    url: String,
}
impl Ollama {
    pub fn new(port: u16) -> Self {
        Self {
            url: format!("http://127.0.0.1:{port}/api"),
        }
    }
    pub fn models(&self) -> Result<Vec<String>> {
        run(async {
            let mut res = client()?
                .get(format!("{}/tags", self.url))
                .send()
                .await
                .map_err(|e| {
                    format!(
                        "Cannot list models at {}. Check that Ollama is running ({e})",
                        self.url
                    )
                })?;
            if !res.status().is_success() {
                return Err("Unexpected model catalog status".into());
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = res.chunk().await? {
                if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
                    return Err("Model catalog too large".into());
                }
                bytes.extend_from_slice(&chunk);
            }
            let catalog: Catalog = serde_json::from_slice(&bytes)?;
            Ok(catalog
                .models
                .into_iter()
                .filter(Model::local)
                .map(|m| m.name)
                .collect())
        })
    }
    pub fn session(&self, requested: Option<&str>) -> Result<Session<'_>> {
        let models = self.models()?;
        let model = match (requested, models.as_slice()) {
            (_, []) => {
                return Err(
                    "No eligible models. Install a local chat model with Ollama first.".into(),
                );
            }
            (None, [one]) => one.clone(),
            (None, _) => {
                return Err(
                    "Multiple models. Run victor models list and select one with --model NAME."
                        .into(),
                );
            }
            (Some(name), _) => models
                .into_iter()
                .find(|m| m == name || m.strip_suffix(":latest") == Some(name))
                .ok_or("Model unavailable. Choose a local model from victor models list.")?,
        };
        Ok(Session {
            client: self,
            model,
            history: vec![],
        })
    }
}

pub struct Session<'a> {
    client: &'a Ollama,
    model: String,
    history: Vec<Message>,
}
impl Session<'_> {
    pub fn model(&self) -> &str {
        &self.model
    }
    pub fn clear(&mut self) {
        self.history.clear()
    }
    pub fn ask(&mut self, prompt: &str) -> Result<String> {
        self.respond(prompt, false, || false, |_| Ok(()))
    }

    /// Commit the turn only after successful completion. A cancelled request
    /// drops its HTTP connection even when the server has sent no bytes.
    pub fn respond(
        &mut self,
        prompt: &str,
        stream: bool,
        cancelled: impl Fn() -> bool,
        mut emit: impl FnMut(&str) -> std::io::Result<()>,
    ) -> Result<String> {
        if prompt.trim().is_empty() || prompt.len() > 65536 {
            return Err("Enter between 1 and 65536 bytes of nonblank input.".into());
        }
        let user = Message {
            role: "user".into(),
            content: prompt.into(),
        };
        let messages: Vec<_> = self.history.iter().chain([&user]).collect();
        let answer = run(async {
            let stop = async {
                while !cancelled() {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            };
            tokio::select! {
                biased;
                _ = stop => Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "Cancelled").into()),
                result = self.receive(&messages, stream, &cancelled, &mut emit) => result,
            }
        })?;
        if cancelled() {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "Cancelled").into());
        }
        if answer.trim().is_empty() {
            return Err("Empty Ollama reply".into());
        }
        self.history.extend([
            user,
            Message {
                role: "assistant".into(),
                content: answer.clone(),
            },
        ]);
        while self.history.len() > 16
            || self.history.iter().map(|m| m.content.len()).sum::<usize>() > 131072
        {
            self.history.drain(..2);
        }
        Ok(answer)
    }

    async fn receive(
        &self,
        messages: &[&Message],
        stream: bool,
        cancelled: &impl Fn() -> bool,
        emit: &mut impl FnMut(&str) -> std::io::Result<()>,
    ) -> Result<String> {
        let mut res = client()?
            .post(format!("{}/chat", self.client.url))
            .json(&serde_json::json!({"model":self.model,"messages":messages,"stream":stream}))
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(format!("Unexpected chat status {}", res.status()).into());
        }
        let mut answer = String::new();
        let mut pending = Vec::new();
        let mut total = 0;
        while let Some(chunk) = res.chunk().await? {
            total += chunk.len();
            if total > 16 * 1024 * 1024 {
                return Err("Ollama response too large".into());
            }
            for part in chunk.split_inclusive(|&b| b == b'\n') {
                if cancelled() {
                    return Err(
                        std::io::Error::new(std::io::ErrorKind::Interrupted, "Cancelled").into(),
                    );
                }
                pending.extend_from_slice(part);
                if pending.len() > 2 * 1024 * 1024 {
                    return Err("Ollama frame too large".into());
                }
                if stream && part.ends_with(b"\n") {
                    if !pending.iter().all(u8::is_ascii_whitespace)
                        && append(&pending, &mut answer, emit)?
                    {
                        return Ok(answer);
                    }
                    pending.clear();
                }
            }
        }
        if !pending.is_empty() && append(&pending, &mut answer, emit)? {
            return Ok(answer);
        }
        Err("Incomplete Ollama reply".into())
    }
}

fn append(
    bytes: &[u8],
    answer: &mut String,
    emit: &mut impl FnMut(&str) -> std::io::Result<()>,
) -> Result<bool> {
    match serde_json::from_slice(bytes)? {
        Frame::Error { error } => Err(format!("Ollama: {error}").into()),
        Frame::Reply { done, message } => {
            if message.role != "assistant" {
                return Err("Unexpected Ollama role".into());
            }
            if answer.len() + message.content.len() > 1024 * 1024 {
                return Err("Ollama answer too large".into());
            }
            if !message.content.is_empty() {
                emit(&message.content)?;
                answer.push_str(&message.content);
            }
            Ok(done)
        }
    }
}
