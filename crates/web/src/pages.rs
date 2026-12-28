use leptos::{ev::SubmitEvent, prelude::*};
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use portfolio_shared::{Entry, Kind};

use crate::{
    app::{EMAIL, GITHUB, LINKEDIN, details_path},
    chat::Waiting,
    greeting::Greeting,
    library::{Library, Shelf},
    path,
};

const QUOTES: [(&str, &str); 5] = [
    ("Fall again, fail better!", "Ashok Bavireddy"),
    ("Live, love, laugh! Be the best version of yourself!", "Dhathri Putty"),
    (
        "Programs must be written for people to read, and only incidentally for machines to execute.",
        "Harold Abelson",
    ),
    ("A very small man can cast a very large shadow.", "Lord Varys"),
    ("With great power comes great responsibility.", "Ben Parker"),
];

#[component]
pub fn Home() -> impl IntoView {
    view! {
        <Title text="Ashok Babu Bavireddy" />
        <section class="hero">
            <div class="hero-in">
                <div class="hero-text">
                    <Greeting />
                    <h1>"Ashok Babu Bavireddy"</h1>
                    <p class="role">"Engineering student and full-stack builder"</p>
                    <p>"I craft digital experiences where design meets code. Always learning. Always building."</p>
                    <p class="actions">
                        <a class="button marigold" href=path("/contact")>"Get in touch"</a>
                        <a class="button ghost" href=path("/chat")>"Ask about my work"</a>
                    </p>
                </div>
                <Photo class="door" />
            </div>
        </section>
        <section class="wrap">
            <h2>"Projects"</h2>
            <Shelved kind=Kind::Projects let:entries>
                <ProjectList entries=entries.into_iter().take(3).collect() />
                <p class="more"><a href=path("/projects")>"See all projects"</a></p>
            </Shelved>
        </section>
        <Quote />
    }
}

#[component]
fn Photo(class: &'static str) -> impl IntoView {
    view! {
        <picture class=class>
            <source
                type="image/webp"
                srcset=format!(
                    "{} 400w, {} 800w",
                    path("/static/img/ashok-400.webp"),
                    path("/static/img/ashok-800.webp"),
                )
                sizes="(min-width: 900px) 380px, 60vw"
            />
            <img
                src=path("/static/img/ashok-800.jpg")
                width="800"
                height="1002"
                alt="Ashok on a hilltop, looking out over a misty valley"
            />
        </picture>
    }
}

#[component]
fn Quote() -> impl IntoView {
    let index = RwSignal::new(0usize);
    view! {
        <section class="wrap quote" aria-label="Quotes I like">
            <figure aria-live="polite">
                <blockquote>{move || QUOTES[index.get()].0}</blockquote>
                <figcaption>{move || QUOTES[index.get()].1}</figcaption>
            </figure>
            <button class="button plain" on:click=move |_| index.update(|i| *i = (*i + 1) % QUOTES.len())>
                "Another quote"
            </button>
        </section>
    }
}

/// Handles waiting, failure and emptiness for a list, and shows it when it is there.
#[component]
fn Shelved<F, V>(kind: Kind, children: F) -> impl IntoView
where
    F: Fn(Vec<Entry>) -> V + Send + Sync + 'static,
    V: IntoView + 'static,
{
    let library = expect_context::<Library>();
    let shelf = library.open(kind);
    move || match shelf.get() {
        Shelf::Loading => view! { <Waiting text="Loading" /> }.into_any(),
        Shelf::Failed => view! {
            <div class="notice" role="alert">
                <p>"This list could not be loaded: the server is not answering."</p>
                <p>"You can try again, or see my work on " <a href=GITHUB>"GitHub"</a> "."</p>
                <button class="button" on:click=move |_| library.retry(kind)>"Try again"</button>
            </div>
        }
        .into_any(),
        Shelf::Ready(entries) if entries.is_empty() => {
            view! { <p class="notice">"Nothing here yet."</p> }.into_any()
        }
        Shelf::Ready(entries) => children(entries).into_any(),
    }
}

#[component]
fn Labels(labels: Vec<String>) -> impl IntoView {
    (!labels.is_empty()).then(|| {
        view! {
            <ul class="labels">{labels.into_iter().map(|l| view! { <li>{l}</li> }).collect_view()}</ul>
        }
    })
}

#[component]
fn ProjectList(entries: Vec<Entry>) -> impl IntoView {
    let rows = entries
        .into_iter()
        .map(|e| {
            view! {
                <li>
                    <div>
                        <h3><a href=details_path(Kind::Projects, &e.id)>{e.heading().to_owned()}</a></h3>
                        <p class="sub">{e.subheading().to_owned()}</p>
                    </div>
                    <div>
                        <p>{e.blurb().to_owned()}</p>
                        <Labels labels=e.labels().to_vec() />
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { <ul class="rows">{rows}</ul> }
}

#[component]
pub fn Projects() -> impl IntoView {
    view! {
        <Title text="Projects | Ashok Babu Bavireddy" />
        <section class="wrap page">
            <h1>"Projects"</h1>
            <p class="lead">"Some things I've built."</p>
            <Shelved kind=Kind::Projects let:entries>
                <ProjectList entries=entries />
            </Shelved>
        </section>
    }
}

/// Groups skills by how confident Ashok is in them, in the order they appear.
fn by_confidence(entries: Vec<Entry>) -> Vec<(String, Vec<Entry>)> {
    let mut groups: Vec<(String, Vec<Entry>)> = vec![];
    for e in entries {
        match groups.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(&e.confidence)) {
            Some((_, list)) => list.push(e),
            None => groups.push((e.confidence.clone(), vec![e])),
        }
    }
    // Skills without a level go last.
    groups.sort_by_key(|(name, _)| name.is_empty());
    groups
}

#[component]
pub fn Skills() -> impl IntoView {
    let group = |(name, list): (String, Vec<Entry>), only: bool| {
        let name = match (name.is_empty(), only) {
            (false, _) => name,
            (true, true) => "All skills".to_owned(),
            (true, false) => "Also".to_owned(),
        };
        let skills = list
            .into_iter()
            .map(|e| {
                view! {
                    <li>
                        <a href=details_path(Kind::Skills, &e.id)>
                            <strong>{e.heading().to_owned()}</strong>
                            <span>{e.subheading().to_owned()}</span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! { <section class="skill-group"><h2>{name}</h2><ul class="skills">{skills}</ul></section> }
    };
    view! {
        <Title text="Skills | Ashok Babu Bavireddy" />
        <section class="wrap page">
            <h1>"Skills"</h1>
            <p class="lead">"What I know, and how well."</p>
            <Shelved kind=Kind::Skills let:entries>
                {
                    let groups = by_confidence(entries);
                    let only = groups.len() == 1;
                    groups.into_iter().map(|g| group(g, only)).collect_view()
                }
            </Shelved>
        </section>
    }
}

#[component]
pub fn Experience() -> impl IntoView {
    let row = |e: Entry| {
        let place = e.location.clone();
        view! {
            <li>
                <div class="when">
                    <p>{e.duration.clone()}</p>
                    <p class="sub">{place}</p>
                </div>
                <div>
                    <h2><a href=details_path(Kind::Experience, &e.id)>{e.heading().to_owned()}</a></h2>
                    <p class="sub">{e.subheading().to_owned()}</p>
                    <p>{e.blurb().to_owned()}</p>
                    <Labels labels=e.labels().to_vec() />
                </div>
            </li>
        }
    };
    view! {
        <Title text="Experience | Ashok Babu Bavireddy" />
        <section class="wrap page">
            <h1>"Experience"</h1>
            <p class="lead">"Where I've worked."</p>
            <Shelved kind=Kind::Experience let:entries>
                <ol class="rows jobs">{entries.into_iter().map(row).collect_view()}</ol>
            </Shelved>
        </section>
    }
}

#[component]
pub fn Details() -> impl IntoView {
    let params = use_params_map();
    let kind = Memo::new(move |_| params.with(|p| p.get("kind")).and_then(|k| Kind::from_slug(&k)));
    let id = Memo::new(move |_| params.with(|p| p.get("id")).unwrap_or_default());

    move || match kind.get() {
        None => view! { <NotFound /> }.into_any(),
        Some(kind) => view! {
            <article class="wrap page">
                <Shelved kind=kind let:entries>
                    {match entries.into_iter().find(|e| e.id == id.get()) {
                        Some(e) => view! { <EntryView kind=kind entry=e /> }.into_any(),
                        None => view! { <NotFound /> }.into_any(),
                    }}
                </Shelved>
            </article>
        }
        .into_any(),
    }
}

#[component]
fn EntryView(kind: Kind, entry: Entry) -> impl IntoView {
    let (list, back) = match kind {
        Kind::Projects => ("/projects", "All projects"),
        Kind::Skills => ("/skills", "All skills"),
        Kind::Experience => ("/experience", "All experience"),
    };
    let blurb = entry.blurb().to_owned();
    // The blurb can be the first paragraph itself: don't print it twice.
    let paragraphs: Vec<String> = entry.description.iter().filter(|p| **p != blurb).cloned().collect();
    let facts: Vec<(&str, String)> = [
        ("When", &entry.duration),
        ("Where", &entry.location),
        ("Source", &entry.source),
        ("Confidence", &entry.confidence),
    ]
    .into_iter()
    .filter(|(_, v)| !v.is_empty())
    .map(|(k, v)| (k, v.clone()))
    .collect();

    view! {
        <Title text=format!("{} | Ashok Babu Bavireddy", entry.heading()) />
        <p class="back"><a href=path(list)>{back}</a></p>
        <h1>{entry.heading().to_owned()}</h1>
        <p class="lead">{entry.subheading().to_owned()}</p>
        <div class="entry">
            <div class="prose">
                <p class="blurb">{blurb}</p>
                {paragraphs.into_iter().map(|p| view! { <p>{p}</p> }).collect_view()}
                {(!entry.contributions.is_empty())
                    .then(|| {
                        view! {
                            <h2>"What I did"</h2>
                            <ul>
                                {entry.contributions.iter().map(|c| view! { <li>{c.clone()}</li> }).collect_view()}
                            </ul>
                        }
                    })}
            </div>
            <aside>
                {(!facts.is_empty())
                    .then(|| {
                        view! {
                            <dl>
                                {facts
                                    .into_iter()
                                    .map(|(k, v)| view! { <div><dt>{k}</dt><dd>{v}</dd></div> })
                                    .collect_view()}
                            </dl>
                        }
                    })}
                <Labels labels=entry.labels().to_vec() />
                {(!entry.links.is_empty())
                    .then(|| {
                        view! {
                            <ul class="links">
                                {entry
                                    .links
                                    .iter()
                                    .map(|l| {
                                        view! {
                                            <li><a class="button plain" href=l.url.clone()>{l.label.clone()}</a></li>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        }
                    })}
            </aside>
        </div>
    }
}

#[component]
pub fn About() -> impl IntoView {
    const PROFILES: [(&str, &str); 5] = [
        ("GitHub", GITHUB),
        ("LinkedIn", LINKEDIN),
        ("LeetCode", "https://leetcode.com/u/ashokbabu_bavireddy/"),
        ("CodeChef", "https://www.codechef.com/users/ashokbabu_bavi"),
        ("Reddit", "https://www.reddit.com/u/luca_kiddo28/s/g6QeSwfXlo"),
    ];
    view! {
        <Title text="About | Ashok Babu Bavireddy" />
        <section class="wrap page about">
            <Photo class="portrait" />
            <div class="prose">
                <h1>"About me"</h1>
                <p>
                    "Hey there! I’m Ashok, an engineering student passionate about building thoughtful digital "
                    "experiences. I enjoy solving problems through code and expressing creativity in design."
                </p>
                <p>
                    "Whether I’m developing full-stack applications, diving into algorithms, or exploring the world "
                    "of machine learning and AI, I love pushing boundaries and learning by doing."
                </p>
                <h2>"Find me on"</h2>
                <ul class="links">
                    {PROFILES
                        .map(|(name, url)| view! { <li><a class="button plain" href=url>{name}</a></li> })
                        .collect_view()}
                </ul>
            </div>
        </section>
    }
}

#[component]
pub fn Contact() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let submit = move |e: SubmitEvent| {
        e.prevent_default();
        let encode = |s: &str| String::from(js_sys::encode_uri_component(s));
        let (name, message) = (name.get_untracked(), message.get_untracked());
        let subject = encode(&format!("Hello from {}", name.trim()));
        let body = encode(&format!("{}\n\n{}", message.trim(), name.trim()));
        window().location().set_href(&format!("mailto:{EMAIL}?subject={subject}&body={body}")).ok();
    };
    view! {
        <Title text="Contact | Ashok Babu Bavireddy" />
        <section class="wrap page contact">
            <div>
                <h1>"Contact me"</h1>
                <p class="lead">
                    "I'd love to hear from you, whether it's a project, an opportunity, or just to say hi."
                </p>
                <p>"Write to " <a href=format!("mailto:{EMAIL}")>{EMAIL}</a></p>
                <p>"Or message me on " <a href=LINKEDIN>"LinkedIn"</a></p>
            </div>
            <form on:submit=submit>
                <label for="name">"Your name"</label>
                <input
                    id="name"
                    autocomplete="name"
                    required
                    on:input=move |e| name.set(event_target_value(&e))
                />
                <label for="message">"Your message"</label>
                <textarea
                    id="message"
                    rows="6"
                    maxlength="1500"
                    required
                    on:input=move |e| message.set(event_target_value(&e))
                ></textarea>
                <button class="button">"Write the email"</button>
                <p class="hint">"This opens your email app with the message filled in. Nothing is sent until you send it."</p>
            </form>
        </section>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <Title text="Page not found | Ashok Babu Bavireddy" />
        <section class="wrap page">
            <h1>"Page not found"</h1>
            <p class="lead">"This address doesn't lead anywhere, or the item was removed."</p>
            <p><a class="button" href=path("/projects")>"See my projects"</a></p>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_group_by_level_with_unrated_last() {
        let skill = |title: &str, confidence: &str| Entry {
            title: title.into(),
            confidence: confidence.into(),
            ..Default::default()
        };
        let groups = by_confidence(vec![
            skill("a", ""),
            skill("b", "High"),
            skill("c", "Learning"),
            skill("d", "high"),
        ]);
        let names: Vec<_> = groups.iter().map(|(n, l)| (n.as_str(), l.len())).collect();
        assert_eq!(names, [("High", 2), ("Learning", 1), ("", 1)]);
    }
}
