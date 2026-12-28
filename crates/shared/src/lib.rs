//! Types shared by the API and the web app, so both sides agree on the JSON.
//!
//! The documents in MongoDB were written by hand over time, so reading is
//! lenient: `null` becomes empty, a lone string becomes a one-item list, and
//! links may be plain URLs or `{ label, url }` objects.

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Projects,
    Skills,
    Experience,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Projects, Kind::Skills, Kind::Experience];

    /// The URL segment, used by the API and by the web app's routes.
    pub fn slug(self) -> &'static str {
        match self {
            Kind::Projects => "projects",
            Kind::Skills => "skills",
            Kind::Experience => "experience",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.slug() == slug)
    }
}

/// A project, a skill or a job. The three share most of their fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    #[serde(rename = "_id", deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub summary: String,
    #[serde(deserialize_with = "list", skip_serializing_if = "Vec::is_empty")]
    pub description: Vec<String>,
    #[serde(deserialize_with = "list", skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(deserialize_with = "links", skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub confidence: String,

    // Experience only.
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub company: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub role: String,
    /// Older documents use `jobRole` instead of `role`. Read it through `heading`.
    #[serde(rename = "jobRole", deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub job_role: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub duration: String,
    #[serde(deserialize_with = "text", skip_serializing_if = "String::is_empty")]
    pub location: String,
    #[serde(deserialize_with = "list", skip_serializing_if = "Vec::is_empty")]
    pub contributions: Vec<String>,
    #[serde(deserialize_with = "list", skip_serializing_if = "Vec::is_empty")]
    pub technologies: Vec<String>,
}

impl Entry {
    /// The main name: a title, or the job role for experience.
    pub fn heading(&self) -> &str {
        [&self.title, &self.job_role, &self.role, &self.company]
            .into_iter()
            .find(|s| !s.is_empty())
            .map_or("Untitled", |s| s.as_str())
    }

    /// The line under the heading: a subtitle, or the company for experience.
    pub fn subheading(&self) -> &str {
        if self.subtitle.is_empty() { &self.company } else { &self.subtitle }
    }

    /// The short text for lists. Falls back to the first paragraph.
    pub fn blurb(&self) -> &str {
        if self.summary.is_empty() {
            self.description.first().map_or("", |s| s.as_str())
        } else {
            &self.summary
        }
    }

    /// Tags, or the technologies of a job.
    pub fn labels(&self) -> &[String] {
        if self.tags.is_empty() { &self.technologies } else { &self.tags }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// `POST /mcp`. The shape predates the Rust rewrite and is kept so that either
/// version of the site can talk to either version of the API.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatRequest {
    pub tool: String,
    pub action: String,
    pub params: ChatParams,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatParams {
    pub prompt: String,
}

impl ChatRequest {
    pub fn new(prompt: impl Into<String>) -> Self {
        ChatRequest {
            tool: "gemini".into(),
            action: "chat".into(),
            params: ChatParams { prompt: prompt.into() },
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<ChatAnswer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatAnswer {
    pub response: String,
}

/// The longest question the chat accepts, in characters.
pub const MAX_PROMPT_CHARS: usize = 1000;

fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default().trim().to_owned())
}

fn list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<Option<String>>),
    }
    let items = match Option::<OneOrMany>::deserialize(d)? {
        None => vec![],
        Some(OneOrMany::One(s)) => vec![s],
        Some(OneOrMany::Many(v)) => v.into_iter().flatten().collect(),
    };
    Ok(items.into_iter().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect())
}

fn links<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Link>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Url(String),
        Full {
            #[serde(default)]
            label: Option<String>,
            #[serde(default)]
            url: Option<String>,
        },
    }
    let raw = Option::<Vec<Raw>>::deserialize(d)?.unwrap_or_default();
    Ok(raw
        .into_iter()
        .filter_map(|r| {
            let (label, url) = match r {
                Raw::Url(url) => (None, url),
                Raw::Full { label, url } => (label, url?),
            };
            let url = url.trim().to_owned();
            // Only web links: this also keeps `javascript:` URLs out of the page.
            let host = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
            let label = label
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| host.split('/').next().unwrap_or(host).to_owned());
            Some(Link { label, url })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(json: &str) -> Entry {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn reads_null_missing_and_single_values() {
        let e =
            entry(r#"{"_id":"1","title":" A ","summary":null,"description":"one","tags":["x",null," "]}"#);
        assert_eq!(e.title, "A");
        assert_eq!(e.summary, "");
        assert_eq!(e.description, ["one"]);
        assert_eq!(e.tags, ["x"]);
        assert_eq!(e.blurb(), "one");
    }

    #[test]
    fn reads_both_role_spellings_even_together() {
        assert_eq!(entry(r#"{"role":"Dev","company":"C"}"#).heading(), "Dev");
        let both = entry(r#"{"role":"Dev","jobRole":"Lead","company":"C"}"#);
        assert_eq!(both.heading(), "Lead");
        assert_eq!(both.subheading(), "C");
    }

    #[test]
    fn links_accept_both_shapes_and_only_web_urls() {
        let e = entry(
            r#"{"links":["https://a.dev/x",{"label":"Code","url":"http://b.dev"},
                {"label":"bad","url":"javascript:alert(1)"},{"label":"none"}]}"#,
        );
        assert_eq!(e.links.len(), 2);
        assert_eq!(e.links[0].label, "a.dev");
        assert_eq!(e.links[1].label, "Code");
    }

    #[test]
    fn slugs_round_trip() {
        for k in Kind::ALL {
            assert_eq!(Kind::from_slug(k.slug()), Some(k));
        }
        assert_eq!(Kind::from_slug("login"), None);
    }
}
