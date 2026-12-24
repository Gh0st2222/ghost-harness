//! Web pages as text, and the passages in them that answer a question.
//!
//! Some large sites turn programs away but offer the same content through an official interface. Those are read there.
//! Where a site refuses and offers nothing else, that is the answer: nothing here pretends to be a person.

use futures_util::StreamExt;
use scraper::{ElementRef, Html, Selector};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::time::Duration;

const LARGEST: usize = 6_000_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub url: String,
    pub title: String,
    /// When it was written or last changed, as far as the page says so: 2026-12-24.
    pub date: Option<String>,
    /// Markdown.
    pub text: String,
}

/// Where requests go. In tests one local server plays every site.
pub fn at(url: &str) -> String {
    static BASE: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("GHOST_SEARCH_URL").ok());
    match &*BASE {
        Some(b) if url.starts_with("https://") => format!("{b}/{}", &url[8..]),
        _ => url.into(),
    }
}

/// An address on the open internet. Search results must not lead into the user's own network.
pub fn is_public(url: &reqwest::Url) -> bool {
    use std::net::IpAddr;
    let Some(host) = url.host_str() else { return false };
    let host = host.trim_matches(['[', ']']).trim_end_matches('.').to_lowercase();
    matches!(url.scheme(), "http" | "https")
        && match host.parse::<IpAddr>() {
            Ok(IpAddr::V4(a)) => !(a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified() || a.is_broadcast()),
            Ok(IpAddr::V6(_)) => false,
            Err(_) => host.contains('.') && ![".local", ".localhost", ".internal", ".lan", ".home", ".arpa"].iter().any(|e| host.ends_with(e)),
        }
}

/// A client for pages found by a search. It follows no link into the user's own network.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("ghost-harness/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(6))
        .redirect(reqwest::redirect::Policy::custom(|a| if a.previous().len() > 6 || !is_public(a.url()) && std::env::var_os("GHOST_SEARCH_URL").is_none() { a.stop() } else { a.follow() }))
        .build()
        .expect("http client")
}

pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { out.push(b as char) } else { out.push_str(&format!("%{b:02X}")) }
    }
    out
}

// ---- reading

pub async fn read(http: &reqwest::Client, url: &str, limit: Duration) -> Result<Page, String> {
    tokio::time::timeout(limit, async {
        if let Ok(u) = reqwest::Url::parse(url) {
            if let Some(p) = official(http, &u).await {
                return Ok(p);
            }
        }
        plain(http, url).await
    })
    .await
    .unwrap_or_else(|_| Err("it took too long".into()))
}

async fn body(res: reqwest::Response) -> Result<Vec<u8>, String> {
    let mut all = vec![];
    let mut s = res.bytes_stream();
    while let Some(b) = s.next().await {
        all.extend_from_slice(&b.map_err(|_| "the download was interrupted")?);
        if all.len() > LARGEST {
            return Err("it is larger than 6 MB".into());
        }
    }
    Ok(all)
}

async fn plain(http: &reqwest::Client, url: &str) -> Result<Page, String> {
    let res = http.get(at(url)).header("Accept", "text/html,text/markdown,application/json,text/plain,application/pdf,*/*;q=0.5").header("Accept-Language", "en,*;q=0.5").send().await.map_err(|_| "the connection failed")?;
    let status = res.status().as_u16();
    match status {
        200..=299 => {}
        401 | 403 | 429 | 451 | 999 => return Err(format!("the site doesn't let programs read it (HTTP {status})")),
        _ => {
            // What the page says about it can help, most of all when it is the user's own server.
            let said = body(res).await.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            let said = crate::util::clip(&if said.trim_start().starts_with('<') { markdown(&said) } else { said }, 1500);
            let why = if matches!(status, 404 | 410) { "the page doesn't exist" } else { "the site reports an error" };
            return Err(format!("{why} (HTTP {status})\n{said}").trim().into());
        }
    }
    let kind = res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    let end = if std::env::var_os("GHOST_SEARCH_URL").is_some() { url.to_string() } else { res.url().to_string() };
    let charset = kind.split("charset=").nth(1).map(|c| c.trim_matches(['"', ' ']).to_string());
    let raw = body(res).await?;
    let name = end.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
    if kind.contains("pdf") || raw.starts_with(b"%PDF") {
        let text = tokio::task::spawn_blocking(move || crate::document::text(std::path::Path::new("page.pdf"), &raw)).await.ok().flatten().unwrap_or_else(|| Err("the PDF can't be read".into()))?;
        return Ok(Page { url: end, title: name, date: None, text });
    }
    if !(kind.is_empty() || ["text", "json", "xml", "javascript", "yaml", "toml"].iter().any(|k| kind.contains(k))) {
        return Err(format!("this is {kind}, not text"));
    }
    let text = decode(&raw, charset);
    if !(kind.contains("html") || kind.is_empty() && text.trim_start().starts_with('<')) {
        return Ok(Page { url: end, title: name, date: None, text: text.trim().into() });
    }
    // Taking a large page apart keeps a processor core busy for a moment.
    tokio::task::spawn_blocking(move || from_html(&end, &text)).await.map_err(|_| "the page can't be read".to_string())?
}

fn decode(raw: &[u8], charset: Option<String>) -> String {
    let head = String::from_utf8_lossy(&raw[..raw.len().min(2048)]).to_lowercase();
    let named = charset.or_else(|| Some(head.split("charset=").nth(1)?.trim_start_matches(['"', '\'']).split(['"', '\'', '>', ' ', ';', '/']).next()?.to_string()));
    let e = named.and_then(|n| encoding_rs::Encoding::for_label(n.as_bytes())).unwrap_or(encoding_rs::UTF_8);
    e.decode(raw).0.into_owned()
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("a valid selector")
}

/// How much is written in it, not counting links. Menus consist of links, articles don't.
fn weight(e: &ElementRef) -> usize {
    static LINK: LazyLock<Selector> = LazyLock::new(|| sel("a"));
    let len = |e: &ElementRef| e.text().map(|t| t.trim().len()).sum::<usize>();
    len(e).saturating_sub(e.select(&LINK).map(|a| len(&a)).sum())
}

pub fn from_html(url: &str, html: &str) -> Result<Page, String> {
    let doc = Html::parse_document(html);
    let meta = |names: &[&str]| {
        names.iter().find_map(|n| doc.select(&sel(&format!("meta[property=\"{n}\"],meta[name=\"{n}\"],meta[itemprop=\"{n}\"]"))).find_map(|e| e.value().attr("content")).map(str::trim).filter(|s| !s.is_empty()).map(String::from))
    };
    let title = doc.select(&sel("title")).next().map(|e| e.text().collect::<String>()).filter(|t| !t.trim().is_empty()).or_else(|| meta(&["og:title"])).unwrap_or_default();
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if ["just a moment", "attention required", "access denied", "are you a robot", "verify you are human"].iter().any(|t| title.to_lowercase().starts_with(t)) {
        return Err("the site doesn't let programs read it".into());
    }
    let json_date = || {
        doc.select(&sel("script[type=\"application/ld+json\"]")).find_map(|e| {
            let t: String = e.text().collect();
            ["\"dateModified\"", "\"datePublished\""].iter().find_map(|k| date(t.split(k).nth(1)?.trim_start_matches([':', ' ', '"', '\n'])))
        })
    };
    let shown = || doc.select(&sel("article time[datetime],main time[datetime]")).find_map(|e| date(e.value().attr("datetime")?));
    let when = meta(&["article:modified_time", "dateModified", "last-modified", "article:published_time", "datePublished", "date", "dc.date"]).and_then(|d| date(&d)).or_else(json_date).or_else(shown);

    let whole = doc.select(&sel("body")).next().unwrap_or_else(|| doc.root_element());
    let all = weight(&whole);
    // The part that holds the article, when the page marks one that isn't just a fragment.
    let best = doc.select(&sel("main,[role=main],article,#content,#main-content,.markdown-body")).map(|e| (weight(&e), e)).max_by_key(|(w, _)| *w);
    let part = best.filter(|(w, _)| *w > 200 && *w * 3 > all).map_or(whole, |(_, e)| e);
    let md = markdown(&part.html());
    if md.len() < 200 && doc.select(&sel("script")).count() > 2 {
        return Err("it only shows its content in a real browser".into());
    }
    Ok(Page { url: url.into(), title, date: when, text: md })
}

/// `2026-12-24T…` and the like, checked for being a date.
fn date(s: &str) -> Option<String> {
    let d = s.trim().get(..10)?;
    chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok().map(|_| d.to_string())
}

pub fn day(seconds: i64) -> Option<String> {
    Some(chrono::DateTime::from_timestamp(seconds, 0)?.format("%Y-%m-%d").to_string())
}

pub fn markdown(html: &str) -> String {
    let c = htmd::HtmlToMarkdown::builder().skip_tags(vec!["script", "style", "nav", "footer", "noscript", "svg", "iframe", "form", "button", "template", "select"]).build();
    let md = c.convert(html).unwrap_or_default();
    let mut out = String::new();
    let mut empty = 0;
    for l in md.lines().map(str::trim_end) {
        empty = if l.trim().is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            out.push_str(l);
            out.push('\n');
        }
    }
    out.trim().into()
}

// ---- official interfaces

async fn json(http: &reqwest::Client, url: &str) -> Option<Value> {
    let r = http.get(at(url)).send().await.ok().filter(|r| r.status().is_success())?;
    serde_json::from_slice(&body(r).await.ok()?).ok()
}

async fn raw(http: &reqwest::Client, url: &str) -> Option<String> {
    let r = http.get(at(url)).send().await.ok().filter(|r| r.status().is_success())?;
    Some(String::from_utf8_lossy(&body(r).await.ok()?).into_owned())
}

/// The name of a Stack Exchange site in its interface.
pub fn exchange(host: &str) -> Option<&str> {
    match host {
        "stackoverflow.com" => Some("stackoverflow"),
        "serverfault.com" => Some("serverfault"),
        "superuser.com" => Some("superuser"),
        "askubuntu.com" => Some("askubuntu"),
        "mathoverflow.net" => Some("mathoverflow.net"),
        h => h.strip_suffix(".stackexchange.com").filter(|s| !s.contains('.')),
    }
}

async fn official(http: &reqwest::Client, u: &reqwest::Url) -> Option<Page> {
    let host = u.host_str()?.trim_start_matches("www.");
    let parts: Vec<&str> = u.path_segments()?.filter(|p| !p.is_empty()).collect();
    let page = |title: String, date: Option<String>, text: String| Some(Page { url: u.to_string(), title, date, text });
    if let (Some(site), ["questions" | "q", n, ..]) = (exchange(host), parts.as_slice()) {
        n.parse::<u64>().ok()?;
        let (q, a) = (format!("https://api.stackexchange.com/2.3/questions/{n}?site={site}&filter=withbody"), format!("https://api.stackexchange.com/2.3/questions/{n}/answers?order=desc&sort=votes&pagesize=6&site={site}&filter=withbody"));
        let (q, a) = tokio::join!(json(http, &q), json(http, &a));
        let q = q?["items"].get(0)?.clone();
        let mut text = format!("## Question ({} votes)\n\n{}", q["score"], markdown(q["body"].as_str()?));
        for a in a.as_ref().and_then(|a| a["items"].as_array()).into_iter().flatten() {
            let when = a["last_activity_date"].as_i64().and_then(day).unwrap_or_default();
            text.push_str(&format!("\n\n## Answer ({} votes{}, {when})\n\n{}", a["score"], if a["is_accepted"] == true { ", accepted" } else { "" }, markdown(a["body"].as_str().unwrap_or(""))));
        }
        return page(markdown(q["title"].as_str()?), q["last_activity_date"].as_i64().and_then(day), text);
    }
    match (host, parts.as_slice()) {
        ("github.com", [o, r]) if !matches!(*o, "topics" | "orgs" | "features" | "marketplace" | "sponsors" | "collections") => {
            let mut text = None;
            for name in ["README.md", "readme.md", "README.rst", "README"] {
                text = raw(http, &format!("https://raw.githubusercontent.com/{o}/{r}/HEAD/{name}")).await;
                if text.is_some() {
                    break;
                }
            }
            // Many start with a block of HTML for their logo.
            page(format!("{o}/{r}"), None, text.map(|t| if t.trim_start().starts_with('<') { markdown_mixed(&t) } else { t })?)
        }
        ("github.com", [o, r, "blob" | "raw", rest @ ..]) if rest.len() > 1 => page(rest.join("/"), None, raw(http, &format!("https://raw.githubusercontent.com/{o}/{r}/{}", rest.join("/"))).await?),
        ("github.com", [o, r, "issues" | "pull", n, ..]) => {
            n.parse::<u64>().ok()?;
            let api = format!("https://api.github.com/repos/{o}/{r}/issues/{n}");
            let v = json(http, &api).await?;
            let mut text = format!("State: {}. Opened {}\n\n{}", v["state"].as_str().unwrap_or("?"), v["created_at"].as_str().and_then(date).unwrap_or_default(), v["body"].as_str().unwrap_or(""));
            if v["comments"].as_u64().unwrap_or(0) > 0 {
                for c in json(http, &format!("{api}/comments?per_page=30")).await.as_ref().and_then(Value::as_array).into_iter().flatten() {
                    text.push_str(&format!("\n\n## Comment by {} ({})\n\n{}", c["user"]["login"].as_str().unwrap_or("?"), c["created_at"].as_str().and_then(date).unwrap_or_default(), c["body"].as_str().unwrap_or("")));
                }
            }
            page(format!("{} ({o}/{r} {n})", v["title"].as_str()?), v["updated_at"].as_str().and_then(date), text)
        }
        ("npmjs.com", ["package", name @ ..]) if !name.is_empty() => {
            let name = name[..if name[0].starts_with('@') { 2.min(name.len()) } else { 1 }].join("/");
            let (v, readme) = (format!("https://registry.npmjs.org/{name}/latest"), format!("https://cdn.jsdelivr.net/npm/{name}/README.md"));
            let (v, readme) = tokio::join!(json(http, &v), raw(http, &readme));
            let v = v?;
            page(format!("{name} on npm"), None, format!("Latest version: {}\nLicence: {}\n{}\n\n{}", v["version"].as_str()?, v["license"].as_str().unwrap_or("?"), v["description"].as_str().unwrap_or(""), readme.unwrap_or_default()))
        }
        ("pypi.org", ["project", name, ..]) => {
            let v = json(http, &format!("https://pypi.org/pypi/{name}/json")).await?;
            let i = &v["info"];
            let when = v["urls"][0]["upload_time"].as_str().and_then(date);
            page(format!("{name} on PyPI"), when.clone(), format!("Latest version: {}, released {}\nPython: {}\n{}\n\n{}", i["version"].as_str()?, when.unwrap_or("?".into()), i["requires_python"].as_str().unwrap_or("any"), i["summary"].as_str().unwrap_or(""), i["description"].as_str().unwrap_or("")))
        }
        ("crates.io", ["crates", name, ..]) => {
            let v = json(http, &format!("https://crates.io/api/v1/crates/{name}")).await?;
            let k = &v["crate"];
            let version = k["max_stable_version"].as_str().or(k["max_version"].as_str())?;
            let when = k["updated_at"].as_str().and_then(date);
            let readme = raw(http, &format!("https://crates.io/api/v1/crates/{name}/{version}/readme")).await.map(|h| markdown(&h)).unwrap_or_default();
            page(format!("{name} on crates.io"), when.clone(), format!("Latest version: {version}, updated {}\nDocumentation: {}\nRepository: {}\n{}\n\n{readme}", when.unwrap_or_default(), k["documentation"].as_str().unwrap_or("-"), k["repository"].as_str().unwrap_or("-"), k["description"].as_str().unwrap_or("").trim()))
        }
        _ => None,
    }
}

/// Markdown with HTML in between, the way READMEs are written.
fn markdown_mixed(t: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for l in t.lines() {
        if l.trim_start().starts_with("```") {
            inside = !inside;
        }
        if inside || !l.contains('<') {
            out.push_str(l);
        } else {
            let mut tag = false;
            out.extend(l.chars().filter(|c| match c {
                '<' => {
                    tag = true;
                    false
                }
                '>' if tag => {
                    tag = false;
                    false
                }
                _ => !tag,
            }));
        }
        out.push('\n');
    }
    out
}

// ---- passages

#[derive(Clone, Debug)]
pub struct Passage {
    /// The headings above it.
    pub under: String,
    pub text: String,
    /// Its place in the page.
    pub at: usize,
    pub score: f64,
}

const PASSAGE: usize = 900;

/// `[text](address)` becomes `text`, and pictures disappear. Addresses cost much and answer nothing.
pub fn without_links(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let picture = rest[..i].ends_with('!');
        out.push_str(&rest[..i - picture as usize]);
        let inner = &rest[i + 1..];
        let mut deep = 1;
        let close = inner.char_indices().find(|(_, c)| {
            deep += (*c == '[') as i32 - (*c == ']') as i32;
            deep == 0
        });
        match close.filter(|(j, _)| inner[j + 1..].starts_with('(')).and_then(|(j, _)| Some((j, j + 2 + inner[j + 2..].find(')')?))) {
            Some((j, end)) => {
                if !picture {
                    out.push_str(&without_links(&inner[..j]));
                }
                rest = &inner[end + 1..];
            }
            None => {
                out.push_str(if picture { "![" } else { "[" });
                rest = inner;
            }
        }
    }
    out + rest
}

/// Cuts a page into pieces that can stand alone: whole paragraphs, lists and code blocks, each with its headings.
pub fn passages(text: &str) -> Vec<Passage> {
    let mut blocks: Vec<(String, String)> = vec![];
    let mut heads: Vec<(usize, String)> = vec![];
    let mut now = String::new();
    let mut fence = false;
    let under = |h: &[(usize, String)]| h.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" > ");
    for l in text.lines() {
        let mark = l.trim_start().starts_with("```");
        let level = l.chars().take_while(|c| *c == '#').count();
        if !fence && !mark && (1..=6).contains(&level) && l[level..].starts_with(' ') {
            blocks.push((under(&heads), std::mem::take(&mut now)));
            heads.retain(|(n, _)| *n < level);
            heads.push((level, without_links(l[level..].trim()).replace(['*', '`'], "").trim().to_string()));
            continue;
        }
        if mark {
            fence = !fence;
        }
        if !fence && !mark && l.trim().is_empty() {
            blocks.push((under(&heads), std::mem::take(&mut now)));
            continue;
        }
        now.push_str(&if fence || mark { l.to_string() } else { without_links(l) });
        now.push('\n');
    }
    blocks.push((under(&heads), now));

    let mut out: Vec<Passage> = vec![];
    for (under, b) in blocks {
        if b.trim().is_empty() {
            continue;
        }
        // Text without a break is cut at line ends or sentences.
        let mut rest = b.trim_end();
        while !rest.is_empty() {
            let end = if rest.len() <= PASSAGE * 3 / 2 {
                rest.len()
            } else {
                let most = crate::util::floor_char(rest, PASSAGE);
                rest[..most].rfind('\n').or_else(|| rest[..most].rfind(". ").map(|i| i + 1)).filter(|i| *i > PASSAGE / 3).unwrap_or(most)
            };
            let piece = rest[..end].trim_end();
            // Short neighbours under the same heading belong together: a sentence and the code it introduces.
            match out.last_mut().filter(|p| p.under == under && p.text.len() + piece.len() < PASSAGE) {
                Some(p) => {
                    p.text.push_str("\n\n");
                    p.text.push_str(piece);
                }
                None => out.push(Passage { under: under.clone(), text: piece.into(), at: out.len(), score: 0.0 }),
            }
            rest = rest[end..].trim_start_matches(['\n', ' ']);
        }
    }
    out
}

const COMMON: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "what", "how", "why", "when", "where", "which", "who", "are", "was", "does", "did", "can", "could", "should", "would", "will", "not", "you", "your", "use", "using", "used", "into", "about", "have", "has", "than", "then", "there", "their", "is", "it", "in", "on", "of", "to", "a", "an", "or", "be", "by", "as", "at", "do", "i", "my", "vs",
];

/// Words as they are compared: small letters, common endings cut, and names like `getItemById` or `max_len` also in parts.
pub fn words(s: &str) -> Vec<String> {
    let mut out = vec![];
    for w in s.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == '+' || c == '#')) {
        let w = w.trim_matches('.');
        if w.is_empty() {
            continue;
        }
        let low = w.to_lowercase();
        let mut parts: Vec<String> = vec![];
        let mut now = String::new();
        let mut last = ' ';
        for c in w.chars() {
            if c == '_' || c == '.' || c.is_uppercase() && last.is_lowercase() {
                if !now.is_empty() {
                    parts.push(std::mem::take(&mut now));
                }
            }
            if c != '_' && c != '.' {
                now.extend(c.to_lowercase());
            }
            last = c;
        }
        parts.push(now);
        // Numbers such as 1.95 mean nothing in pieces.
        if parts.len() > 1 && !low.starts_with(|c: char| c.is_ascii_digit()) {
            out.extend(parts.into_iter().filter(|p| p.len() > 1).map(|p| stem(&p)));
        }
        out.push(stem(&low));
    }
    out
}

fn stem(w: &str) -> String {
    if w.len() < 5 || !w.is_ascii() {
        return w.into();
    }
    for (end, put) in [("ations", "at"), ("ation", "at"), ("ies", "y"), ("ing", ""), ("ed", ""), ("es", ""), ("s", ""), ("e", "")] {
        if let Some(b) = w.strip_suffix(end).filter(|b| b.len() >= 3 && !(end == "s" && b.ends_with('s'))) {
            return format!("{b}{put}");
        }
    }
    w.into()
}

/// A question, ready to be compared with passages.
pub struct Wanted {
    terms: Vec<String>,
    pairs: Vec<(String, String)>,
    /// What stood in quotes.
    exact: Vec<String>,
}

impl Wanted {
    pub fn new(query: &str) -> Self {
        let all: Vec<String> = words(query).into_iter().filter(|w| !COMMON.contains(&w.as_str())).collect();
        let pairs = all.windows(2).map(|w| (w[0].clone(), w[1].clone())).collect();
        let mut seen = HashSet::new();
        let terms = all.into_iter().filter(|w| seen.insert(w.clone())).collect();
        let exact = query.split('"').skip(1).step_by(2).map(|s| s.trim().to_lowercase()).filter(|s| s.len() > 2).collect();
        Self { terms, pairs, exact }
    }

    /// Scores the passages of several pages against each other: rare words count more, and so does covering all of the question.
    pub fn score(&self, pages: &mut [(String, Vec<Passage>)]) {
        let mut docs: Vec<(HashMap<String, f64>, f64, HashSet<(String, String)>)> = vec![];
        let mut found: HashMap<&str, f64> = HashMap::new();
        for (title, list) in pages.iter() {
            let title: HashSet<String> = words(title).into_iter().collect();
            for p in list {
                let body = words(&p.text);
                let len = body.len() as f64;
                let pairs = body.windows(2).map(|w| (w[0].clone(), w[1].clone())).filter(|w| self.pairs.contains(w)).collect();
                let mut n: HashMap<String, f64> = HashMap::new();
                for w in body {
                    *n.entry(w).or_default() += 1.0;
                }
                // Headings and the title say what a passage is about, even when it doesn't repeat it.
                for w in words(&p.under) {
                    *n.entry(w).or_default() += 1.0;
                }
                for w in &title {
                    *n.entry(w.clone()).or_default() += 0.4;
                }
                for t in &self.terms {
                    if n.contains_key(t) {
                        *found.entry(t).or_default() += 1.0;
                    }
                }
                docs.push((n, len, pairs));
            }
        }
        let total = docs.len() as f64;
        let mean = docs.iter().map(|d| d.1).sum::<f64>() / total.max(1.0);
        let rare: Vec<f64> = self.terms.iter().map(|t| (1.0 + (total + 1.0) / (found.get(t.as_str()).copied().unwrap_or(0.0) + 0.5)).ln()).collect();
        let sum: f64 = rare.iter().sum::<f64>().max(0.01);
        for (p, (n, len, pairs)) in pages.iter_mut().flat_map(|(_, l)| l.iter_mut()).zip(docs) {
            let (mut s, mut covered) = (0.0, 0.0);
            for (t, r) in self.terms.iter().zip(&rare) {
                let f = n.get(t).copied().unwrap_or(0.0);
                if f > 0.0 {
                    s += r * f * 2.2 / (f + 1.2 * (0.35 + 0.65 * len / mean.max(1.0)));
                    covered += r * f.min(1.0);
                }
            }
            let cover = covered / sum;
            let low = p.text.to_lowercase();
            let exact = self.exact.iter().filter(|e| low.contains(e.as_str())).count() as f64;
            // Between 0 and about 1, so results of different questions can be compared.
            p.score = (s / (sum * 2.2)) * (0.4 + 0.6 * cover) + 0.05 * (pairs.len() as f64).min(4.0) + 0.25 * exact;
            // A line or two is rarely the answer, and long lists of links and names never are.
            if len < 12.0 {
                p.score *= 0.6;
            }
            // Buttons, menus and form labels leave many lines of a word or two behind.
            let lines: Vec<usize> = p.text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.split_whitespace().count()).collect();
            if !p.text.contains("```") && lines.len() > 5 && lines.iter().filter(|n| **n < 4).count() * 2 > lines.len() {
                p.score *= 0.6;
            }
        }
    }
}

/// The best passages of one page in reading order, as far as they fit.
pub fn best(list: &[Passage], room: usize, most: usize) -> Vec<Passage> {
    let mut by: Vec<&Passage> = list.iter().filter(|p| p.score > 0.0).collect();
    by.sort_by(|a, b| b.score.total_cmp(&a.score));
    let Some(top) = by.first().map(|p| p.score) else { return vec![] };
    let (mut left, mut out) = (room, vec![]);
    for p in by.into_iter().take(most * 2) {
        if out.len() == most || p.score < top * 0.45 {
            break;
        }
        if p.text.len() <= left || out.is_empty() {
            let mut p = p.clone();
            p.text = crate::util::clip(&p.text, room);
            left = left.saturating_sub(p.text.len());
            out.push(p);
        }
    }
    out.sort_by_key(|p| p.at);
    out
}

/// Passages for the model, with their headings and a mark where something was left out.
pub fn joined(list: &[Passage]) -> String {
    let mut out = String::new();
    let mut last: Option<&Passage> = None;
    for p in list {
        if let Some(l) = last {
            out.push_str(if l.at + 1 == p.at { "\n\n" } else { "\n\n[...]\n\n" });
        }
        if !p.under.is_empty() && last.is_none_or(|l| l.under != p.under) {
            out.push_str(&format!("**{}**\n", p.under));
        }
        out.push_str(&p.text);
        last = Some(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_out_of_the_own_network() {
        let ok = |u: &str| is_public(&reqwest::Url::parse(u).unwrap());
        assert!(ok("https://docs.rs/tokio") && ok("http://93.184.216.34/x"));
        for u in ["http://localhost:3000", "http://127.0.0.1", "http://192.168.1.1", "http://10.0.0.8", "http://169.254.169.254/latest", "http://router", "http://nas.local", "http://[::1]/", "file:///C:/x", "http://0.0.0.0"] {
            assert!(!ok(u), "{u}");
        }
    }

    #[test]
    fn finds_the_article_its_title_and_date() {
        let menu = "<li><a href='/x'>Some menu entry that is long</a></li>".repeat(60);
        let html = format!("<html><head><title> Tide\n tables </title><meta property='article:modified_time' content='2026-03-04T10:00:00Z'></head><body><nav><ul>{menu}</ul></nav><div><ul>{menu}</ul></div><main><h1>Tides</h1><p>{}</p><pre><code>let high = 1;</code></pre></main><footer>Imprint</footer></body></html>", "The water rises twice a day. ".repeat(20));
        let p = from_html("https://a.example/x", &html).unwrap();
        assert_eq!((p.title.as_str(), p.date.as_deref()), ("Tide tables", Some("2026-03-04")));
        assert!(p.text.starts_with("# Tides") && p.text.contains("let high = 1;") && !p.text.contains("menu entry") && !p.text.contains("Imprint"), "{}", p.text);
        // A small box that calls itself an article must not hide the page around it.
        let p = from_html("u", &format!("<body><article>Ad</article><div>{}</div></body>", "The real text is here. ".repeat(30))).unwrap();
        assert!(p.text.contains("The real text"));
        assert!(from_html("u", "<title>Just a moment...</title><body>x</body>").unwrap_err().contains("programs"));
        assert!(from_html("u", "<body><div id=root></div><script></script><script></script><script></script></body>").unwrap_err().contains("real browser"));
    }

    #[test]
    fn removes_addresses_but_not_words() {
        assert_eq!(without_links("See [the **docs**](https://a.b/c) and ![x](y.png)a[0] [open"), "See the **docs** and a[0] [open");
        assert_eq!(without_links("[![Build](b.svg)](https://ci) done"), " done");
    }

    #[test]
    fn compares_words_and_names() {
        assert_eq!(words("getItemById max_len 1.95"), ["get", "item", "by", "id", "getitembyid", "max", "len", "max_len", "1.95"]);
        assert_eq!(words("canceled tasks"), words("cancel task"));
        assert_eq!(words("C++ c#"), ["c++", "c#"]);
    }

    #[test]
    fn keeps_code_whole_and_finds_the_answer() {
        let filler = |t: &str| format!("## {t}\n\n{}\n\n", "This part talks about something else entirely and is not useful here. ".repeat(12));
        let text = format!("# Guide\n\n{}## Cancel safety\n\nA `recv` call inside select is cancel safe:\n\n```rust\nselect! {{\n\n  m = rx.recv() => {{}}\n}}\n```\n\n{}", filler("Install"), filler("Licence"));
        let list = passages(&text);
        assert!(list.iter().all(|p| p.text.matches("```").count() % 2 == 0));
        let mut pages = vec![("Guide".to_string(), list)];
        Wanted::new("is recv cancel safe in select").score(&mut pages);
        let b = best(&pages[0].1, 2000, 3);
        assert_eq!(b.len(), 1, "{b:?}");
        assert!(b[0].under == "Guide > Cancel safety" && b[0].text.contains("rx.recv()"));
        assert!(joined(&b).starts_with("**Guide > Cancel safety**\n"));
    }

    #[test]
    fn long_text_is_cut_at_sentences() {
        let list = passages(&"A sentence with ünïcode in it. ".repeat(300));
        assert!(list.len() > 5 && list.iter().all(|p| p.text.len() <= PASSAGE * 3 / 2 && p.text.ends_with('.')));
    }
}
