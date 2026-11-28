//! Talking to the server. One request is in flight at a time.

use std::sync::{Arc, Mutex};

use eframe::egui;
use sccache_dash_api::{Range, View};

/// A request sent to the server; its answer is picked up on a later frame.
pub struct Answer {
    slot: Arc<Mutex<Option<Result<ehttp::Response, String>>>>,
}

impl Answer {
    pub fn send(request: ehttp::Request, ctx: &egui::Context) -> Self {
        let slot = Arc::new(Mutex::new(None));
        let sink = Arc::clone(&slot);
        let ctx = ctx.clone();
        ehttp::fetch(request, move |result| {
            if let Ok(mut sink) = sink.lock() {
                *sink = Some(result);
            }
            ctx.request_repaint();
        });
        Self { slot }
    }

    /// The answer, once it has arrived.
    pub fn take(&self) -> Option<Result<ehttp::Response, String>> {
        self.slot.lock().ok().and_then(|mut slot| slot.take())
    }
}

/// Ask for the view of a range.
pub fn view(range: Range) -> ehttp::Request {
    ehttp::Request::get(format!("/api/view?range={}", crate::fmt::range_code(range)))
}

/// Ask the server to zero sccache's counters.
pub fn zero() -> ehttp::Request {
    ehttp::Request::post("/api/zero", Vec::new())
}

/// The view inside a server answer.
pub fn view_from(answer: Result<ehttp::Response, String>) -> Result<View, String> {
    let response = answer?;
    if !response.ok {
        return Err(format!(
            "the server answered {} {}{}",
            response.status,
            response.status_text,
            body_hint(response.text())
        ));
    }
    serde_json::from_slice(&response.bytes)
        .map_err(|error| format!("the server's answer could not be read ({error})"))
}

/// Whether a request that changes something was accepted.
pub fn accepted(answer: Result<ehttp::Response, String>) -> Result<(), String> {
    let response = answer?;
    if response.ok {
        Ok(())
    } else {
        Err(format!(
            "the server answered {} {}{}",
            response.status,
            response.status_text,
            body_hint(response.text())
        ))
    }
}

fn body_hint(body: Option<&str>) -> String {
    let body = body.map_or("", |body| body.trim());
    if body.is_empty() {
        String::new()
    } else {
        let shown: String = body.chars().take(200).collect();
        format!(": {shown}")
    }
}

/// Have the browser download a file the server serves.
pub fn download(url: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;

        let document = web_sys::window()
            .and_then(|window| window.document())
            .ok_or("the browser has no document")?;
        let element = document
            .create_element("a")
            .map_err(|error| error.as_string().unwrap_or_default())?;
        let link = element
            .dyn_into::<web_sys::HtmlAnchorElement>()
            .map_err(|_| "the browser could not make a download link".to_owned())?;
        link.set_href(url);
        link.set_attribute("download", "")
            .map_err(|error| error.as_string().unwrap_or_default())?;
        link.click();
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = url;
        Err("saving files is only wired up for the browser".into())
    }
}
