use std::sync::LazyLock;

use brr_core::Error;
use brr_core::web::{Recency, SearchEngine, SearchHit};
use serde_json::{Map, Value};

#[cfg(test)]
mod tests;

// Recency is emitted before region so a week/de URL contains the AC-13 pairs
// `tbs=qdr:w&gl=de`, `df=w&kl=de-de`, and `tf=pw&country=de`.
const GOOGLE_SEARCH: &str = "https://www.google.com/search";
const GOOGLE_ORIGIN: &str = "https://www.google.com";
// Google's opaque result links; a request without cookies answers with a redirect to the target.
pub const GOOGLE_GOTO: &str = "https://www.google.com/goto?";
const DDG_SEARCH: &str = "https://duckduckgo.com/";
const BRAVE_SEARCH: &str = "https://search.brave.com/search";
const DEFAULT_LANG: &str = "en";
const PARAM_TBS: &str = "tbs";
const PARAM_GL: &str = "gl";
const PARAM_DF: &str = "df";
const PARAM_KL: &str = "kl";
const PARAM_TF: &str = "tf";
const PARAM_COUNTRY: &str = "country";
const GOOGLE_DAY: &str = "qdr:d";
const GOOGLE_WEEK: &str = "qdr:w";
const GOOGLE_MONTH: &str = "qdr:m";
const GOOGLE_YEAR: &str = "qdr:y";
const DDG_DAY: &str = "d";
const DDG_WEEK: &str = "w";
const DDG_MONTH: &str = "m";
const DDG_YEAR: &str = "y";
const BRAVE_DAY: &str = "pd";
const BRAVE_WEEK: &str = "pw";
const BRAVE_MONTH: &str = "pm";
const BRAVE_YEAR: &str = "py";
const HEX: [u8; 16] = *b"0123456789ABCDEF";

// Live SERP markup drifts. extract_script and the fixtures share these.
pub(super) const GOOGLE_ROOT: &str = "#search";
const GOOGLE_TITLE: &str = "a > h3";
const GOOGLE_SNIPPET: &str = ".VwiC3b, [data-sncf]";
pub(super) const GOOGLE_AD: &str = "[data-text-ad], #tads";
pub(super) const GOOGLE_NO_RESULTS: &str = "#topstuff .med";
pub(super) const DDG_RESULT: &str = "article[data-testid=result]";
const DDG_TITLE: &str = "a[data-testid=result-title-a]";
const DDG_SNIPPET: &str = "[data-result=snippet]";
pub(super) const DDG_AD: &str = "[data-testid=ad], .result--ad";
pub(super) const DDG_NO_RESULTS: &str = "[data-testid=no-results]";
pub(super) const BRAVE_RESULT: &str = ".snippet[data-type=web]";
const BRAVE_TITLE: &str = ".title";
pub(super) const BRAVE_SNIPPET: &str = ".generic-snippet .content, .snippet-description";
pub(super) const BRAVE_CITE: &str = "cite.snippet-url";
const BRAVE_AD: &str = "[data-type=ad], .ad";
pub(super) const BRAVE_NO_RESULTS: &str = ".no-results";
const ENGINE_GOOGLE: &str = "google";
const ENGINE_DDG: &str = "duckduckgo";
const ENGINE_BRAVE: &str = "brave";
const KEY_TITLE: &str = "title";
const KEY_URL: &str = "url";
const KEY_SNIPPET: &str = "snippet";
const KEY_RESULTS: &str = "results";
const KEY_NO_RESULTS: &str = "no_results";
const FIELD_RESULTS: &str = "results";

// An expression: page.evaluate(challenge_script()) returns a bool. Built from the marker
// lists so those consts are not dead in a non-test build.
const CHALLENGE_TAIL: &str = r#"
  const title = document.title || '';
  if (titles.some((marker) => title.includes(marker))) return true;
  if (selectors.some((selector) => document.querySelector(selector))) return true;
  return false;
})()"#;

// Non-Google also scans the ad selector, so an ad is a candidate the filter must drop.
// Google's `a > h3` walk already sees ads inside #search.
const EXTRACT_SCRIPT: &str = r##"(function () {
  const limit = %%LIMIT%%;
  const engine = %%ENGINE%%;
  const scan = %%SCAN%%;
  const titleSel = %%TITLE_SEL%%;
  const snippetSel = %%SNIPPET_SEL%%;
  const adSel = %%AD_SEL%%;
  const noResultsSel = %%NO_RESULTS_SEL%%;
  const citeSel = %%CITE_SEL%%;

  function text(el) {
    if (!el) return "";
    return (el.textContent || "").replace(/\s+/g, " ").trim();
  }

  function decodeParam(href, name) {
    const query = (href.split("#")[0].split("?")[1]) || "";
    const prefix = name + "=";
    for (const part of query.split("&")) {
      if (part.slice(0, prefix.length) !== prefix) continue;
      const raw = part.slice(prefix.length).replace(/\+/g, " ");
      try {
        return decodeURIComponent(raw);
      } catch (e) {
        return raw;
      }
    }
    return "";
  }

  function unwrap(href) {
    if (href.indexOf("/url?") !== -1) {
      const target = decodeParam(href, "q");
      if (/^https?:\/\//i.test(target)) return target;
    }
    if (href.indexOf("uddg=") !== -1) {
      const target = decodeParam(href, "uddg");
      if (target) return target;
    }
    // Google's opaque /goto? links are relative to Google, not to wherever the page was served.
    if (engine === %%ENGINE_GOOGLE%% && href.charAt(0) === "/" && href.charAt(1) !== "/") {
      return %%GOOGLE_ORIGIN%% + href;
    }
    return href;
  }

  function isAd(el) {
    return !!(el && el.closest(adSel));
  }

  function hrefOf(el) {
    if (!el) return "";
    const anchor = el.closest("a") || el.querySelector("a");
    if (!anchor) return "";
    return anchor.getAttribute("href") || "";
  }

  // Brave cloaks its links (/go/v1#token, decoded by its own script on click); the cite shows
  // the origin and the path as a breadcrumb. A crumb that is cut or is not a path keeps the origin.
  function citeUrl(block) {
    const cite = block.querySelector(citeSel);
    if (!cite) return "";
    const parts = text(cite).split("\u203a").map((part) => part.trim());
    const origin = parts[0];
    if (!/^https?:\/\/[^\/\s]+$/i.test(origin)) return "";
    const crumbs = parts.slice(1);
    if (crumbs.some((crumb) => !crumb || crumb === "\u2026" || crumb === "..." || /\s/.test(crumb))) {
      return origin;
    }
    return crumbs.length ? origin + "/" + crumbs.join("/") : origin;
  }

  const results = [];
  const seen = Object.create(null);

  function push(titleEl, href, snippetEl) {
    if (results.length >= limit) return;
    const title = text(titleEl);
    const url = unwrap(href || "");
    if (!title || !url || seen[url]) return;
    seen[url] = true;
    results.push({
      %%KEY_TITLE%%: title,
      %%KEY_URL%%: url,
      %%KEY_SNIPPET%%: text(snippetEl)
    });
  }

  if (engine === %%ENGINE_GOOGLE%%) {
    const root = document.querySelector(scan);
    if (root) {
      for (const heading of root.querySelectorAll(titleSel)) {
        const anchor = heading.parentElement;
        if (!anchor || isAd(anchor)) continue;
        let node = anchor;
        let snippetEl = null;
        while (node && node !== root) {
          if (node.querySelectorAll(titleSel).length === 1) {
            const found = node.querySelector(snippetSel);
            if (found && !isAd(found)) {
              snippetEl = found;
              break;
            }
          }
          node = node.parentElement;
        }
        push(heading, anchor.getAttribute("href") || "", snippetEl);
      }
    }
  } else {
    for (const block of document.querySelectorAll(scan + ", " + adSel)) {
      if (isAd(block)) continue;
      const titleEl = block.querySelector(titleSel);
      let href = hrefOf(titleEl);
      if (engine === %%ENGINE_BRAVE%% && !/^https?:\/\//i.test(href)) href = citeUrl(block);
      push(titleEl, href, block.querySelector(snippetSel));
    }
  }

  return {
    %%KEY_RESULTS%%: results,
    %%KEY_NO_RESULTS%%: !!document.querySelector(noResultsSel)
  };
})()"##;

pub(crate) const CHALLENGE_TITLES: &[&str] = &["Just a moment", "Prove your humanity"];

pub(crate) const CHALLENGE_SELECTORS: &[&str] = &[
    "#challenge-form",
    "#cf-challenge-running",
    "iframe[src*=\"challenges.cloudflare.com\"]",
    "iframe[src*=\"captcha-delivery.com\"]",
    "#px-captcha",
    "form[action*=\"/sorry/\"]",
    "#captcha-form",
    "[data-testid=\"anomaly-modal\"]",
    ".captcha-wrapper",
];

// Buttons a challenge waits for a person to press (Brave's proof of work: "Verify").
pub const CHALLENGE_CLICKS: &[&str] = &["button:has-text(\"Verify\")"];

// DDG's kl is not the ISO code (gb is uk-en). One language per country; the other
// published variant (be-fr, ca-fr, ch-fr, …) is omitted. Non-ISO codes (xa, ct, xl, wt)
// have no key.
pub(super) const DDG_REGIONS: &[(&str, &str)] = &[
    ("ar", "ar-es"),
    ("at", "at-de"),
    ("au", "au-en"),
    ("be", "be-nl"),
    ("bg", "bg-bg"),
    ("br", "br-pt"),
    ("ca", "ca-en"),
    ("ch", "ch-de"),
    ("cl", "cl-es"),
    ("cn", "cn-zh"),
    ("co", "co-es"),
    ("cz", "cz-cs"),
    ("de", "de-de"),
    ("dk", "dk-da"),
    ("ee", "ee-et"),
    ("es", "es-es"),
    ("fi", "fi-fi"),
    ("fr", "fr-fr"),
    ("gb", "uk-en"),
    ("gr", "gr-el"),
    ("hk", "hk-tzh"),
    ("hr", "hr-hr"),
    ("hu", "hu-hu"),
    ("id", "id-id"),
    ("ie", "ie-en"),
    ("il", "il-he"),
    ("in", "in-en"),
    ("it", "it-it"),
    ("jp", "jp-jp"),
    ("kr", "kr-kr"),
    ("lt", "lt-lt"),
    ("lv", "lv-lv"),
    ("mx", "mx-es"),
    ("my", "my-ms"),
    ("nl", "nl-nl"),
    ("no", "no-no"),
    ("nz", "nz-en"),
    ("pe", "pe-es"),
    ("ph", "ph-en"),
    ("pl", "pl-pl"),
    ("pt", "pt-pt"),
    ("ro", "ro-ro"),
    ("ru", "ru-ru"),
    ("se", "se-sv"),
    ("sg", "sg-en"),
    ("sk", "sk-sk"),
    ("sl", "sl-sl"),
    ("th", "th-th"),
    ("tr", "tr-tr"),
    ("tw", "tw-tzh"),
    ("ua", "ua-uk"),
    ("us", "us-en"),
    ("ve", "ve-es"),
    ("vn", "vn-vi"),
    ("za", "za-en"),
];

pub fn url(
    engine: SearchEngine,
    query: &str,
    recency: Option<Recency>,
    region: Option<&str>,
    locale: Option<&str>,
    limit: u32,
) -> String {
    let query = encode_component(query);

    match engine {
        SearchEngine::Google => {
            let lang = language(locale);
            let mut built = format!("{GOOGLE_SEARCH}?q={query}&num={limit}&hl={lang}");
            if let Some(recency) = recency {
                push_param(&mut built, PARAM_TBS, google_tbs(recency));
            }
            if let Some(code) = country_code(region) {
                push_param(&mut built, PARAM_GL, &code);
            }
            built
        }
        SearchEngine::Duckduckgo => {
            let mut built = format!("{DDG_SEARCH}?q={query}");
            if let Some(recency) = recency {
                push_param(&mut built, PARAM_DF, ddg_df(recency));
            }
            if let Some(kl) = ddg_kl(region) {
                push_param(&mut built, PARAM_KL, kl);
            }
            built
        }
        SearchEngine::Brave => {
            let mut built = format!("{BRAVE_SEARCH}?q={query}");
            if let Some(recency) = recency {
                push_param(&mut built, PARAM_TF, brave_tf(recency));
            }
            if let Some(code) = country_code(region) {
                push_param(&mut built, PARAM_COUNTRY, &code);
            }
            built
        }
    }
}

pub fn challenge_script() -> &'static str {
    static SCRIPT: LazyLock<String> = LazyLock::new(render_challenge_script);

    LazyLock::force(&SCRIPT).as_str()
}

fn render_challenge_script() -> String {
    let mut script = String::from("(() => {\n  const titles = [");
    push_js_list(&mut script, CHALLENGE_TITLES);
    script.push_str("];\n  const selectors = [");
    push_js_list(&mut script, CHALLENGE_SELECTORS);
    script.push_str("];");
    script.push_str(CHALLENGE_TAIL);
    script
}

fn push_js_list(out: &mut String, items: &[&str]) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        push_js_single(out, item);
    }
}

// Single quotes so a marker's `"` stays in the source the tests search for.
fn push_js_single(out: &mut String, value: &str) {
    out.push('\'');
    for ch in value.chars() {
        if ch == '\\' || ch == '\'' {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('\'');
}

pub fn extract_script(engine: SearchEngine, limit: u32) -> String {
    let (name, scan, title, snippet, ad, no_results) = match engine {
        SearchEngine::Google => (
            ENGINE_GOOGLE,
            GOOGLE_ROOT,
            GOOGLE_TITLE,
            GOOGLE_SNIPPET,
            GOOGLE_AD,
            GOOGLE_NO_RESULTS,
        ),
        SearchEngine::Duckduckgo => (
            ENGINE_DDG,
            DDG_RESULT,
            DDG_TITLE,
            DDG_SNIPPET,
            DDG_AD,
            DDG_NO_RESULTS,
        ),
        SearchEngine::Brave => (
            ENGINE_BRAVE,
            BRAVE_RESULT,
            BRAVE_TITLE,
            BRAVE_SNIPPET,
            BRAVE_AD,
            BRAVE_NO_RESULTS,
        ),
    };

    EXTRACT_SCRIPT
        .replace("%%ENGINE_GOOGLE%%", &js_string(ENGINE_GOOGLE))
        .replace("%%GOOGLE_ORIGIN%%", &js_string(GOOGLE_ORIGIN))
        .replace("%%ENGINE_BRAVE%%", &js_string(ENGINE_BRAVE))
        .replace("%%CITE_SEL%%", &js_string(BRAVE_CITE))
        .replace("%%ENGINE%%", &js_string(name))
        .replace("%%LIMIT%%", &limit.to_string())
        .replace("%%SCAN%%", &js_string(scan))
        .replace("%%TITLE_SEL%%", &js_string(title))
        .replace("%%SNIPPET_SEL%%", &js_string(snippet))
        .replace("%%AD_SEL%%", &js_string(ad))
        .replace("%%NO_RESULTS_SEL%%", &js_string(no_results))
        .replace("%%KEY_TITLE%%", KEY_TITLE)
        .replace("%%KEY_URL%%", KEY_URL)
        .replace("%%KEY_SNIPPET%%", KEY_SNIPPET)
        .replace("%%KEY_RESULTS%%", KEY_RESULTS)
        .replace("%%KEY_NO_RESULTS%%", KEY_NO_RESULTS)
}

pub fn parse_extracted(value: Value) -> Result<(Vec<SearchHit>, bool), Error> {
    let object = value
        .as_object()
        .ok_or_else(|| invalid(FIELD_RESULTS, "search extraction was not an object"))?;
    let no_results = object
        .get(KEY_NO_RESULTS)
        .and_then(Value::as_bool)
        .ok_or_else(|| {
            invalid(
                KEY_NO_RESULTS,
                "search extraction is missing a bool `no_results`",
            )
        })?;
    let results = object
        .get(KEY_RESULTS)
        .and_then(Value::as_array)
        .ok_or_else(|| {
            invalid(
                FIELD_RESULTS,
                "search extraction is missing a results array",
            )
        })?;
    let mut hits = Vec::with_capacity(results.len());
    for (index, item) in results.iter().enumerate() {
        let Some(hit) = item.as_object() else {
            return Err(invalid(
                &format!("results[{index}]"),
                "search extraction hit was not an object",
            ));
        };
        hits.push(SearchHit {
            title: hit_string(hit, KEY_TITLE, index)?,
            url: hit_string(hit, KEY_URL, index)?,
            snippet: hit_string(hit, KEY_SNIPPET, index)?,
        });
    }

    Ok((hits, no_results))
}

fn google_tbs(recency: Recency) -> &'static str {
    match recency {
        Recency::Day => GOOGLE_DAY,
        Recency::Week => GOOGLE_WEEK,
        Recency::Month => GOOGLE_MONTH,
        Recency::Year => GOOGLE_YEAR,
    }
}

fn ddg_df(recency: Recency) -> &'static str {
    match recency {
        Recency::Day => DDG_DAY,
        Recency::Week => DDG_WEEK,
        Recency::Month => DDG_MONTH,
        Recency::Year => DDG_YEAR,
    }
}

fn brave_tf(recency: Recency) -> &'static str {
    match recency {
        Recency::Day => BRAVE_DAY,
        Recency::Week => BRAVE_WEEK,
        Recency::Month => BRAVE_MONTH,
        Recency::Year => BRAVE_YEAR,
    }
}

fn language(locale: Option<&str>) -> String {
    let locale = locale.unwrap_or(DEFAULT_LANG);
    let subtag = locale
        .split(['-', '_'])
        .next()
        .filter(|part| !part.is_empty())
        .unwrap_or(DEFAULT_LANG);

    encode_component(&subtag.to_ascii_lowercase())
}

fn country_code(region: Option<&str>) -> Option<String> {
    let region = region.filter(|code| !code.is_empty())?;

    Some(encode_component(&region.to_ascii_lowercase()))
}

fn ddg_kl(region: Option<&str>) -> Option<&'static str> {
    let region = region.filter(|code| !code.is_empty())?;

    DDG_REGIONS
        .iter()
        .find(|(iso, _)| iso.eq_ignore_ascii_case(region))
        .map(|(_, kl)| *kl)
}

fn push_param(url: &mut String, key: &str, value: &str) {
    url.push('&');
    url.push_str(key);
    url.push('=');
    url.push_str(value);
}

fn encode_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if matches!(
            byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~'
        ) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[(byte >> 4) as usize]));
            encoded.push(char::from(HEX[(byte & 0xf) as usize]));
        }
    }

    encoded
}

fn js_string(value: &str) -> String {
    format!("{value:?}")
}

fn hit_string(hit: &Map<String, Value>, field: &str, index: usize) -> Result<String, Error> {
    hit.get(field)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| Error::InvalidArgument {
            field: format!("results[{index}].{field}"),
            message: format!("search extraction is missing a string `{field}`"),
        })
}

fn invalid(field: &str, message: &str) -> Error {
    Error::InvalidArgument {
        field: field.to_string(),
        message: message.to_string(),
    }
}
