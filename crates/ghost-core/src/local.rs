//! Pages that run on this computer, such as development servers.

use futures_util::future::join_all;
use serde::Serialize;
use std::time::Duration;

/// Where the usual tools listen.
const PORTS: [u16; 27] = [1313, 3000, 3001, 3002, 3003, 4000, 4173, 4174, 4200, 4321, 5000, 5173, 5174, 5175, 5176, 5500, 6006, 7860, 8000, 8001, 8080, 8081, 8088, 8501, 8787, 8888, 9000];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Page {
    pub url: String,
    pub title: String,
}

fn title(html: &str) -> String {
    let low = html.to_ascii_lowercase();
    let Some(from) = low.find("<title").and_then(|i| low[i..].find('>').map(|j| i + j + 1)) else { return String::new() };
    let to = low[from..].find("</title").map_or(from, |i| from + i);
    let text = html[from..to].split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    text.chars().take(80).collect()
}

async fn ask(http: &reqwest::Client, port: u16) -> Option<Page> {
    let url = format!("http://localhost:{port}");
    let r = http.get(&url).header("accept", "text/html").send().await.ok()?;
    let html = r.headers().get("content-type")?.to_str().ok()?.contains("html");
    if !html || r.status().is_server_error() {
        return None;
    }
    let mut body = vec![];
    let mut r = r;
    while let Ok(Some(b)) = r.chunk().await {
        body.extend_from_slice(&b);
        if body.len() > 60_000 {
            break;
        }
    }
    Some(Page { title: title(&String::from_utf8_lossy(&body)), url })
}

/// Everything in the usual places that answers with a web page.
pub async fn pages() -> Vec<Page> {
    let Ok(http) = reqwest::Client::builder().timeout(Duration::from_millis(1200)).no_proxy().redirect(reqwest::redirect::Policy::none()).build() else { return vec![] };
    join_all(PORTS.iter().map(|p| ask(&http, *p))).await.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles() {
        assert_eq!(super::title("<html><TITLE lang=en> Tide &amp;\n times </TITLE>"), "Tide & times");
        assert_eq!(super::title("<title>never closed"), "");
        assert_eq!(super::title("no title"), "");
    }
}
