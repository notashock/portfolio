use gloo_net::http::Request;
use leptos::{ev::SubmitEvent, prelude::*, task::spawn_local};
use leptos_meta::Title;
use portfolio_shared::{ChatRequest, ChatResponse, MAX_PROMPT_CHARS};

use crate::{API, markdown};

const STARTERS: [&str; 3] =
    ["What has Ashok built?", "Which languages and tools does he know?", "Where has he worked?"];

#[derive(Clone, PartialEq)]
enum Message {
    Visitor(String),
    Assistant(String),
    Problem(String),
}

/// Lives above the pages, so the conversation survives a visit to another one.
#[derive(Clone, Copy)]
pub struct Conversation {
    messages: RwSignal<Vec<Message>>,
    waiting: RwSignal<bool>,
}

impl Conversation {
    pub fn new() -> Self {
        Conversation { messages: RwSignal::new(vec![]), waiting: RwSignal::new(false) }
    }

    fn ask(self, question: String) {
        if question.is_empty() || self.waiting.get_untracked() {
            return;
        }
        self.messages.update(|m| m.push(Message::Visitor(question.clone())));
        self.waiting.set(true);
        spawn_local(async move {
            let reply = match send(question).await {
                Ok(text) => Message::Assistant(text),
                Err(text) => Message::Problem(text),
            };
            self.messages.update(|m| m.push(reply));
            self.waiting.set(false);
        });
    }
}

async fn send(question: String) -> Result<String, String> {
    const UNREACHABLE: &str = "The assistant can't be reached. Check your connection, or ask again in a minute: \
                               the server may still be waking up.";
    let reply = Request::post(&format!("{API}/mcp"))
        .json(&ChatRequest::new(question))
        .map_err(|_| UNREACHABLE.to_owned())?
        .send()
        .await
        .map_err(|_| UNREACHABLE.to_owned())?;
    let body: ChatResponse = reply.json().await.map_err(|_| UNREACHABLE.to_owned())?;
    match body {
        ChatResponse { success: true, data: Some(answer), .. } => Ok(answer.response),
        ChatResponse { error: Some(e), .. } => Err(format!("{}.", e.trim_end_matches('.'))),
        _ => Err(UNREACHABLE.to_owned()),
    }
}

#[component]
pub fn ChatPage() -> impl IntoView {
    let chat = expect_context::<Conversation>();
    let draft = RwSignal::new(String::new());
    let end = NodeRef::<leptos::html::Div>::new();

    Effect::new(move |_| {
        let started = chat.messages.with(|m| !m.is_empty());
        chat.waiting.track();
        if let (true, Some(end)) = (started, end.get()) {
            end.scroll_into_view();
        }
    });

    let send = move || {
        if !chat.waiting.get_untracked() {
            chat.ask(draft.get_untracked().trim().to_owned());
            draft.set(String::new());
        }
    };

    view! {
        <Title text="Ask about my work | Ashok Babu Bavireddy" />
        <div class="chat">
            <div class="log" role="log" aria-label="Conversation">
                <h1 class:sr=move || chat.messages.with(|m| !m.is_empty())>"Ask about my work"</h1>
                <Show when=move || chat.messages.with(Vec::is_empty)>
                    <div class="chat-start">
                        <p>"An AI assistant answers from my projects, skills and experience. It can make mistakes."</p>
                        <div class="starters">
                            {STARTERS
                                .map(|q| view! { <button on:click=move |_| chat.ask(q.into())>{q}</button> })
                                .collect_view()}
                        </div>
                    </div>
                </Show>
                {move || {
                    chat.messages
                        .get()
                        .into_iter()
                        .map(|m| match m {
                            Message::Visitor(t) => view! { <p class="msg visitor">{t}</p> }.into_any(),
                            Message::Assistant(t) => {
                                view! { <div class="msg assistant" inner_html=markdown::to_html(&t)></div> }.into_any()
                            }
                            Message::Problem(t) => view! { <p class="msg problem">{t}</p> }.into_any(),
                        })
                        .collect_view()
                }}
                <Show when=move || chat.waiting.get()>
                    <Waiting text="Thinking" />
                </Show>
                <div node_ref=end></div>
            </div>
            <form
                class="composer"
                on:submit=move |e: SubmitEvent| {
                    e.prevent_default();
                    send();
                }
            >
                <label class="sr" for="question">"Your question"</label>
                <textarea
                    id="question"
                    rows="1"
                    placeholder="Ask a question"
                    enterkeyhint="send"
                    maxlength=MAX_PROMPT_CHARS.to_string()
                    prop:value=move || draft.get()
                    on:input=move |e| draft.set(event_target_value(&e))
                    on:keydown=move |e| {
                        // Enter also confirms a word in an Indic or CJK keyboard: leave that alone.
                        if e.key() == "Enter" && !e.shift_key() && !e.is_composing() {
                            e.prevent_default();
                            send();
                        }
                    }
                ></textarea>
                <button
                    class="button"
                    disabled=move || chat.waiting.get() || draft.with(|d| d.trim().is_empty())
                >
                    "Send"
                </button>
            </form>
        </div>
    }
}

/// A short status. CSS shows the second line only after a few seconds.
#[component]
pub fn Waiting(text: &'static str) -> impl IntoView {
    view! {
        <div class="waiting" role="status">
            <p>{text} <span class="dots" aria-hidden="true"></span></p>
            <p class="late">"The server sleeps when nobody is visiting. Waking it can take a minute."</p>
        </div>
    }
}
