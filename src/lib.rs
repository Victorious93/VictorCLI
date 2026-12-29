//! Loopback-only Ollama client and in-memory conversations.
pub mod plan;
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
struct Reply {
    done: bool,
    message: Message,
}

pub struct Ollama {
    agent: ureq::Agent,
    url: String,
}
impl Ollama {
    pub fn new(port: u16) -> Self {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(180)))
            .build()
            .into();
        Self {
            agent,
            url: format!("http://127.0.0.1:{port}/api"),
        }
    }
    pub fn models(&self) -> Result<Vec<String>> {
        let mut res = self
            .agent
            .get(format!("{}/tags", self.url))
            .call()
            .map_err(|e| {
                format!(
                    "Cannot list models at {}. Check that Ollama is running ({e})",
                    self.url
                )
            })?;
        if !res.status().is_success() {
            return Err("Unexpected model catalog status".into());
        }
        let catalog: Catalog = res.body_mut().read_json()?;
        Ok(catalog
            .models
            .into_iter()
            .filter(Model::local)
            .map(|m| m.name)
            .collect())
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
        if prompt.trim().is_empty() || prompt.len() > 65536 {
            return Err("Enter between 1 and 65536 bytes of nonblank input.".into());
        }
        let user = Message {
            role: "user".into(),
            content: prompt.into(),
        };
        let messages: Vec<_> = self.history.iter().chain([&user]).collect();
        let mut res = self
            .client
            .agent
            .post(format!("{}/chat", self.client.url))
            .send_json(
                serde_json::json!({"model":self.model,"messages":messages,"stream":false}),
            )?;
        if !res.status().is_success() {
            return Err("Unexpected chat status".into());
        }
        let reply: Reply = res.body_mut().read_json()?;
        if !reply.done
            || reply.message.role != "assistant"
            || reply.message.content.trim().is_empty()
        {
            return Err("Incomplete or empty Ollama reply".into());
        }
        let answer = reply.message.content.clone();
        self.history.extend([user, reply.message]);
        while self.history.len() > 16
            || self.history.iter().map(|m| m.content.len()).sum::<usize>() > 131072
        {
            self.history.drain(..2);
        }
        Ok(answer)
    }
}
