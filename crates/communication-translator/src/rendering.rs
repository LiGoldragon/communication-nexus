//! A Mermaid chart drawn as a PNG, with the Mermaid bundle and the headless
//! Chromium it is given. Two browser runs, no image decoding: the first
//! loads the chart into a page and reports the size it was drawn at, the
//! second takes a screenshot of exactly that size. Everything the drawing
//! depends on is data: the `Engine` (the browser, its flags, the bundle)
//! and the `Look` (theme, background, scale, margin), each one datom
//! argument. The renderer writes the PNG into the file named by its last
//! argument.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use datom_codec::{Actualizing, Budget, Composing, Potential};

use crate::generated::render::{Engine, Look};

/// Why the program is not started: its arguments are not an `Engine` datom
/// and a `Look` datom.
#[derive(Debug, PartialEq, Eq)]
pub enum RenderRefusal {
    /// The engine, look or output-file argument is missing or there is an extra argument.
    Usage,
    /// One of the two is not the datom it is meant to be.
    Invalid {
        argument: &'static str,
        reason: String,
    },
}

impl std::fmt::Display for RenderRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage => write!(
                formatter,
                "usage: communication-render '<Engine datom>' '<Look datom>' output-file, the chart on standard input: \
                 Engine is {{ browser [ flag ] bundle window-floor }}, Look is {{ Default background scale margin }}"
            ),
            Self::Invalid { argument, reason } => {
                write!(
                    formatter,
                    "the {argument} argument is not a datom of its kind: {reason}"
                )
            }
        }
    }
}

impl std::error::Error for RenderRefusal {}

/// A value read from one datom argument, within Signal's own bounds as the
/// CLIs' configuration is.
pub trait DatomReading: Sized {
    fn from_datom(text: &str) -> Result<Self, String>;
}

impl<Value: Composing> DatomReading for Value {
    fn from_datom(text: &str) -> Result<Self, String> {
        let mut budget = Budget {
            remaining: i64::try_from(signal::MAXIMUM_SIGNAL_BYTES)
                .expect("Signal's bound fits i64"),
            reader: protos::ReaderBudget::try_from(signal::MAXIMUM_SIGNAL_BYTES)
                .expect("Signal's bound fits the reader budget"),
            depth: 0,
            maximum_depth: i64::try_from(signal::MAXIMUM_SIGNAL_DEPTH)
                .expect("Signal's depth fits i64"),
        };
        Potential::<Value>::from(text.trim())
            .actualize(&mut budget)
            .map_err(|error| format!("{error:?}"))
    }
}

/// What the program is started with: how to draw, and how the chart looks.
pub struct Renderer {
    pub engine: Engine,
    pub look: Look,
    pub output: PathBuf,
}

/// A `Renderer` read from the two datoms and the private output path.
pub trait RendererReading: Sized {
    fn from_arguments(arguments: impl Iterator<Item = String>) -> Result<Self, RenderRefusal>;
}

impl RendererReading for Renderer {
    fn from_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Self, RenderRefusal> {
        let (Some(engine), Some(look), Some(output), None) = (
            arguments.next(),
            arguments.next(),
            arguments.next(),
            arguments.next(),
        ) else {
            return Err(RenderRefusal::Usage);
        };
        Ok(Self {
            engine: Engine::from_datom(&engine).map_err(|reason| RenderRefusal::Invalid {
                argument: "Engine",
                reason,
            })?,
            look: Look::from_datom(&look).map_err(|reason| RenderRefusal::Invalid {
                argument: "Look",
                reason,
            })?,
            output: PathBuf::from(output),
        })
    }
}

/// Why a chart was not drawn: the one line the diagnostic is.
#[derive(Debug, PartialEq, Eq)]
pub struct RenderFailure(pub String);

impl std::fmt::Display for RenderFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RenderFailure {}

impl From<std::io::Error> for RenderFailure {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

/// One text as one line: its lines trimmed, the empty ones dropped, the
/// rest joined.
pub trait Lining {
    fn one_line(&self) -> String;
}

impl Lining for str {
    fn one_line(&self) -> String {
        self.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

/// The last thing a program said on its standard error, as one line.
trait LastWord {
    fn last_word(&self) -> String;
}

impl LastWord for [u8] {
    fn last_word(&self) -> String {
        String::from_utf8_lossy(self)
            .lines()
            .map(str::trim)
            .rev()
            .find(|line| !line.is_empty())
            .unwrap_or("nothing on standard error")
            .to_owned()
    }
}

/// What the first run's page reports in its `result` element.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The chart is drawn, this many CSS pixels wide and high.
    Drawn { width: u64, height: u64 },
    /// Mermaid refused the chart, with this message.
    Refused(String),
    /// The page reported neither.
    Silent,
}

/// An `Outcome` read from the page the browser dumped.
pub trait OutcomeReading {
    fn outcome(&self) -> Outcome;
}

impl OutcomeReading for str {
    fn outcome(&self) -> Outcome {
        const MARK: &str = "id=\"result\"";
        let Some(start) = self.find(MARK) else {
            return Outcome::Silent;
        };
        let rest = &self[start + MARK.len()..];
        let Some(open) = rest.find('>') else {
            return Outcome::Silent;
        };
        let rest = &rest[open + 1..];
        let Some(close) = rest.find("</pre>") else {
            return Outcome::Silent;
        };
        let text = rest[..close].unescaped();
        let text = text.trim();
        if let Some(message) = text.strip_prefix("error ") {
            return Outcome::Refused(message.to_owned());
        }
        let mut words = text.split_whitespace();
        match (words.next(), words.next(), words.next(), words.next()) {
            (Some("size"), Some(width), Some(height), None) => {
                match (width.parse::<u64>(), height.parse::<u64>()) {
                    (Ok(width), Ok(height)) if width > 0 && height > 0 => {
                        Outcome::Drawn { width, height }
                    }
                    _ => Outcome::Silent,
                }
            }
            _ => Outcome::Silent,
        }
    }
}

/// Text as the browser's HTML serialization wrote it, read back.
pub trait Unescaping {
    fn unescaped(&self) -> String;
}

impl Unescaping for str {
    fn unescaped(&self) -> String {
        self.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&nbsp;", "\u{a0}")
            .replace("&amp;", "&")
    }
}

/// The page the browser loads: its skeleton is the only behaviour written
/// here, its theme, colour and margin are the `Look`'s.
pub trait Paging {
    /// The page for this chart, with the bundle loaded by the relative name.
    fn page(&self, chart: &str, bundle: &str) -> String;
}

impl Paging for Look {
    fn page(&self, chart: &str, bundle: &str) -> String {
        // `<` is escaped so that no chart text can close the script it is in.
        let chart = serde_json::Value::String(chart.to_owned())
            .to_string()
            .replace('<', "\\u003c");
        let theme = match self.theme {
            crate::Theme::Default => "default",
            crate::Theme::Neutral => "neutral",
            crate::Theme::Dark => "dark",
            crate::Theme::Base => "base",
        };
        let theme = serde_json::Value::String(theme.into()).to_string();
        let bundle = serde_json::Value::String(bundle.to_owned()).to_string();
        format!(
            r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<style>
html, body {{ margin: 0; background: {background}; }}
#container {{ width: max-content; padding: {margin}px; background: {background}; }}
#container svg {{ display: block; }}
#result {{ display: none; }}
</style>
<script src={bundle_attribute}></script>
</head>
<body>
<div id="container"></div>
<pre id="result"></pre>
<script type="application/json" id="chart">{chart}</script>
<script>
(async () => {{
  const result = document.getElementById('result');
  try {{
    mermaid.initialize({{ startOnLoad: false, securityLevel: 'strict', theme: {theme} }});
    const source = JSON.parse(document.getElementById('chart').textContent);
    const drawn = await mermaid.render('drawing', source);
    const container = document.getElementById('container');
    container.innerHTML = drawn.svg;
    const svg = container.querySelector('svg');
    const box = svg.viewBox.baseVal;
    svg.setAttribute('width', box.width);
    svg.setAttribute('height', box.height);
    svg.style.maxWidth = 'none';
    const rectangle = container.getBoundingClientRect();
    result.textContent = 'size ' + Math.ceil(rectangle.width) + ' ' + Math.ceil(rectangle.height);
  }} catch (error) {{
    result.textContent = 'error ' + (error && error.message ? error.message : String(error));
  }}
}})();
</script>
</body>
</html>
"#,
            background = self.background.0,
            margin = self.margin.0,
            bundle_attribute = bundle,
            chart = chart,
            theme = theme,
        )
    }
}

/// A directory made for one drawing, removed when it goes out of scope,
/// whether the drawing succeeded or not.
pub struct Workspace {
    directory: PathBuf,
}

impl Workspace {
    /// A fresh browser directory under the translator's workspace for the call.
    pub fn create_in(parent: &Path) -> std::io::Result<Self> {
        let moment = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let directory = parent.join(format!(
            "communication-render-{}-{moment}",
            std::process::id()
        ));
        std::fs::create_dir(&directory)?;
        Ok(Self { directory })
    }

    pub fn path(&self) -> &Path {
        &self.directory
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// The two runs of the browser one drawing is made of.
pub trait Browsing {
    /// The browser's command in this workspace: the engine's flags, then a
    /// profile of its own inside it, then these arguments.
    fn command(&self, workspace: &Workspace, arguments: &[String]) -> Command;
}

impl Browsing for Engine {
    fn command(&self, workspace: &Workspace, arguments: &[String]) -> Command {
        let mut command = Command::new(&self.browser.0);
        command
            .args(self.browser_flag_vector.iter().map(|flag| &flag.0))
            .arg(format!(
                "--user-data-dir={}",
                workspace.path().join("profile").display()
            ))
            .args(arguments)
            .stdin(Stdio::null());
        command
    }
}

/// A browser run that ended: what it wrote, or why it failed with its last
/// word on standard error.
pub trait Finishing {
    fn finish(&mut self, what: &str) -> Result<Output, RenderFailure>;
}

impl Finishing for Command {
    fn finish(&mut self, what: &str) -> Result<Output, RenderFailure> {
        let output = self.output().map_err(|error| {
            RenderFailure(format!("{what}: the browser did not start: {error}"))
        })?;
        if output.status.success() {
            Ok(output)
        } else {
            Err(RenderFailure(format!(
                "{what}: the browser ended with {}: {}",
                output.status,
                output.stderr.last_word()
            )))
        }
    }
}

/// A chart drawn as the bytes of a PNG.
pub trait Drawing {
    fn draw(&self, chart: &str) -> Result<Vec<u8>, RenderFailure>;
}

impl Drawing for Renderer {
    fn draw(&self, chart: &str) -> Result<Vec<u8>, RenderFailure> {
        let parent = self
            .output
            .parent()
            .ok_or_else(|| RenderFailure("the output file has no parent directory".into()))?;
        let workspace = Workspace::create_in(parent)?;
        let directory = workspace.path();
        const BUNDLE: &str = "mermaid.js";
        const PAGE: &str = "page.html";
        const PICTURE: &str = "chart.png";
        std::fs::copy(&self.engine.bundle.0, directory.join(BUNDLE))?;
        std::fs::write(directory.join(PAGE), self.look.page(chart, BUNDLE))?;
        let address = format!("file://{}", directory.join(PAGE).display());

        let dump = self
            .engine
            .command(&workspace, &["--dump-dom".to_owned(), address.clone()])
            .finish("the chart did not render")?;
        let stdout = String::from_utf8_lossy(&dump.stdout);
        let (width, height) = match stdout.outcome() {
            Outcome::Refused(message) => return Err(RenderFailure(message.one_line())),
            Outcome::Silent => {
                return Err(RenderFailure(format!(
                    "the chart did not render: {}",
                    dump.stderr.last_word()
                )));
            }
            Outcome::Drawn { width, height } => (width, height),
        };

        // Below the engine's window floor the browser paints only the top of
        // its window and the rest of the screenshot is blank, so a shorter
        // chart is shot in a window of the floor's height, the page's own
        // background filling the rest.
        let height = height.max(u64::try_from(self.engine.window_floor.0).unwrap_or(0));
        let picture = directory.join(PICTURE);
        self.engine
            .command(
                &workspace,
                &[
                    "--hide-scrollbars".to_owned(),
                    format!("--window-size={width},{height}"),
                    format!("--force-device-scale-factor={}", self.look.scale.0),
                    format!("--screenshot={}", picture.display()),
                    address,
                ],
            )
            .finish("the screenshot failed")?;
        Ok(std::fs::read(&picture)?)
    }
}
