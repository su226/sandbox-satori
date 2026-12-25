use std::collections::HashMap;
use std::io;
use std::mem::replace;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{anyhow, bail};
use async_tempfile::TempFile;
use base64::prelude::*;
use bytes::BytesMut;
use hex::ToHex;
use regex::Regex;
use sha2::digest::Output;
use sha2::{Digest, Sha256};
use sqlx::{Row, SqliteConnection};
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use url::Url;

use crate::satori::element::{AttrValue, Element, dump, parse};

pub struct MessageText {
    pub content: Vec<Element>,
}

fn trim_end_in_place(string: &mut String) {
    let len = string.trim_end().len();
    unsafe {
        string.as_mut_vec().set_len(len);
    }
}

fn trim_end_elements(elements: &mut Vec<Element>) {
    while let Some(element) = elements.last_mut() {
        if let Some(text) = element.get_text_mut() {
            trim_end_in_place(text);
            if !text.is_empty() {
                break;
            }
        } else if element.tag != "br" {
            trim_end_elements(&mut element.children);
            if !element.children.is_empty() {
                break;
            }
        }
        elements.pop();
    }
}

fn trim_start_elements(elements: &[Element]) -> Vec<Element> {
    let mut result = Vec::new();
    let mut clone_from = 0;
    for element in elements.iter() {
        clone_from += 1;
        if let Some(text) = element.get_text() {
            let trimmed = text.trim_start();
            if !trimmed.is_empty() {
                result.push(Element::text(trimmed.into()));
                break;
            }
        } else if element.tag != "br" {
            let trimmed = trim_start_elements(&element.children);
            if !trimmed.is_empty() {
                result.push(Element {
                    tag: element.tag.clone(),
                    attrs: element.attrs.clone(),
                    children: trimmed,
                });
                break;
            }
        }
    }
    result.extend(elements[clone_from..].iter().cloned());
    result
}

pub enum FileVariant {
    Image,
    Audio,
    Video,
    File,
}

pub struct MessageFile {
    pub variant: FileVariant,
    pub url: String,
}

pub struct MessageMention {
    pub id: String,
    pub name: String,
}

pub enum MessagePart {
    Text(MessageText),
    File(MessageFile),
    At(MessageMention),
    Sharp(MessageMention),
}

pub struct Message {
    pub parts: Vec<MessagePart>,
    pub quote: Option<Element>,
}

impl Message {
    pub fn new() -> Self {
        Self {
            parts: Vec::new(),
            quote: None,
        }
    }

    pub fn clean(self) -> Self {
        let mut result = Self::new();
        for part in self.parts {
            match part {
                MessagePart::Text(mut text) => {
                    trim_end_elements(&mut text.content);
                    let text = trim_start_elements(&text.content);
                    if !text.is_empty() {
                        result
                            .parts
                            .push(MessagePart::Text(MessageText { content: text }));
                    }
                }
                part => result.parts.push(part),
            }
        }
        result.quote = self.quote;
        result
    }
}

enum Style {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Spoiler,
    Code,
    Superscript,
    Subscript,
    Link(String),
}

impl Style {
    fn push_to<'a>(&'_ self, elements: &'a mut Vec<Element>) -> &'a mut Element {
        match self {
            Style::Bold => elements.push_mut(Element {
                tag: "b".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Italic => elements.push_mut(Element {
                tag: "i".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Underline => elements.push_mut(Element {
                tag: "u".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Strikethrough => elements.push_mut(Element {
                tag: "s".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Spoiler => elements.push_mut(Element {
                tag: "spl".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Code => elements.push_mut(Element {
                tag: "code".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Superscript => elements.push_mut(Element {
                tag: "sup".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Subscript => elements.push_mut(Element {
                tag: "sub".into(),
                attrs: HashMap::new(),
                children: Vec::new(),
            }),
            Style::Link(href) => {
                let mut attrs = HashMap::new();
                attrs.insert("href".into(), AttrValue::Str(href.clone()));
                elements.push_mut(Element {
                    tag: "a".into(),
                    attrs,
                    children: Vec::new(),
                })
            }
        }
    }
}

fn push_text(current: &mut Vec<Element>, text: &str) {
    let mut splitted = text.split("\n");
    let Some(first) = splitted.next() else {
        return;
    };
    current.push(Element::text(first.into()));
    for next in splitted {
        current.push(Element::br());
        current.push(Element::text(next.into()));
    }
}

fn last_is_br(elements: &[Element]) -> bool {
    if let Some(child) = elements.last() {
        if child.tag == "br" {
            true
        } else {
            last_is_br(&child.children)
        }
    } else {
        false
    }
}

pub struct MessageSanitizer {
    current: Message,
    messages: Vec<Message>,
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    spoiler: bool,
    code: bool,
    superscript: bool,
    subscript: bool,
    link: bool,
    stack: Vec<Style>,
}

impl MessageSanitizer {
    fn new() -> Self {
        Self {
            current: Message::new(),
            messages: Vec::new(),
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            spoiler: false,
            code: false,
            superscript: false,
            subscript: false,
            link: false,
            stack: Vec::new(),
        }
    }

    fn push_stack(&mut self, style: Style) {
        if let Some(MessagePart::Text(text)) = self.current.parts.last_mut() {
            let mut elements = &mut text.content;
            for _ in &self.stack {
                elements = &mut elements.last_mut().unwrap().children;
            }
            style.push_to(elements);
        }
        self.stack.push(style);
    }

    fn flush(&mut self) {
        let current = replace(&mut self.current, Message::new());
        let current = current.clean();
        if !current.parts.is_empty() {
            self.messages.push(current);
        }
    }

    fn visit(&mut self, element: &Element) {
        match element.tag.as_str() {
            "text" => {
                let Some(content) = element.get_text() else {
                    return;
                };
                if let Some(MessagePart::Text(text)) = self.current.parts.last_mut() {
                    let mut current = &mut text.content;
                    for _ in &self.stack {
                        current = &mut current.last_mut().unwrap().children;
                    }
                    push_text(current, content);
                } else {
                    let mut elements = Vec::new();
                    let mut current = &mut elements;
                    for style in &self.stack {
                        current = &mut style.push_to(current).children;
                    }
                    push_text(current, content);
                    self.current
                        .parts
                        .push(MessagePart::Text(MessageText { content: elements }));
                }
            }
            "b" | "strong" => {
                if self.bold {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Bold);
                    self.bold = true;
                    self.render(&element.children);
                    self.bold = false;
                    self.stack.pop();
                }
            }
            "i" | "em" => {
                if self.italic {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Italic);
                    self.italic = true;
                    self.render(&element.children);
                    self.italic = false;
                    self.stack.pop();
                }
            }
            "u" | "ins" => {
                if self.underline {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Underline);
                    self.underline = true;
                    self.render(&element.children);
                    self.underline = false;
                    self.stack.pop();
                }
            }
            "s" | "del" => {
                if self.strikethrough {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Strikethrough);
                    self.strikethrough = true;
                    self.render(&element.children);
                    self.strikethrough = false;
                    self.stack.pop();
                }
            }
            "spl" => {
                if self.spoiler {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Spoiler);
                    self.spoiler = true;
                    self.render(&element.children);
                    self.spoiler = false;
                    self.stack.pop();
                }
            }
            "code" => {
                if self.code {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Code);
                    self.code = true;
                    self.render(&element.children);
                    self.code = false;
                    self.stack.pop();
                }
            }
            "sup" => {
                if self.superscript {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Superscript);
                    self.superscript = true;
                    self.render(&element.children);
                    self.superscript = false;
                    self.stack.pop();
                }
            }
            "sub" => {
                if self.subscript {
                    self.render(&element.children);
                } else {
                    self.push_stack(Style::Subscript);
                    self.subscript = true;
                    self.render(&element.children);
                    self.subscript = false;
                    self.stack.pop();
                }
            }
            "a" => {
                if let Some(href) = element.get_attr_str("href")
                    && !self.link
                {
                    self.push_stack(Style::Link(href.into()));
                    self.link = true;
                    self.render(&element.children);
                    self.link = false;
                    self.stack.pop();
                } else {
                    self.render(&element.children);
                }
            }
            "br" => {
                if let Some(MessagePart::Text(text)) = self.current.parts.last_mut() {
                    let mut current = &mut text.content;
                    for _ in &self.stack {
                        current = &mut current.last_mut().unwrap().children;
                    }
                    current.push(Element::br());
                }
            }
            "p" => {
                if let Some(MessagePart::Text(text)) = self.current.parts.last_mut()
                    && !last_is_br(&text.content)
                {
                    let mut current = &mut text.content;
                    for _ in &self.stack {
                        current = &mut current.last_mut().unwrap().children;
                    }
                    current.push(Element::br());
                }
                self.render(&element.children);
                if let Some(MessagePart::Text(text)) = self.current.parts.last_mut()
                    && !last_is_br(&text.content)
                {
                    let mut current = &mut text.content;
                    for _ in &self.stack {
                        current = &mut current.last_mut().unwrap().children;
                    }
                    current.push(Element::br());
                }
            }
            "message" => {
                self.flush();
                self.render(&element.children);
                self.flush();
            }
            "img" => {
                if let Some(src) = element.get_attr_str("src") {
                    self.current.parts.push(MessagePart::File(MessageFile {
                        variant: FileVariant::Image,
                        url: src.into(),
                    }));
                }
            }
            "audio" => {
                if let Some(src) = element.get_attr_str("src") {
                    self.current.parts.push(MessagePart::File(MessageFile {
                        variant: FileVariant::Audio,
                        url: src.into(),
                    }));
                }
            }
            "video" => {
                if let Some(src) = element.get_attr_str("src") {
                    self.current.parts.push(MessagePart::File(MessageFile {
                        variant: FileVariant::Video,
                        url: src.into(),
                    }));
                }
            }
            "file" => {
                if let Some(src) = element.get_attr_str("src") {
                    self.current.parts.push(MessagePart::File(MessageFile {
                        variant: FileVariant::File,
                        url: src.into(),
                    }));
                }
            }
            "at" => {
                if let Some(id) = element.get_attr_str("id") {
                    self.current.parts.push(MessagePart::At(MessageMention {
                        id: id.into(),
                        name: String::new(),
                    }));
                }
            }
            "sharp" => {
                if let Some(id) = element.get_attr_str("id") {
                    self.current.parts.push(MessagePart::Sharp(MessageMention {
                        id: id.into(),
                        name: String::new(),
                    }));
                }
            }
            "quote" => {
                if let Some(id) = element.get_attr_str("id") {
                    let mut attrs = HashMap::new();
                    attrs.insert("id".into(), AttrValue::Str(id.into()));
                    let element = Element {
                        tag: "quote".into(),
                        attrs,
                        children: Vec::new(),
                    };
                    self.current.quote = Some(element);
                }
            }
            _ => self.render(&element.children),
        }
    }

    fn render(&mut self, elements: &[Element]) {
        for element in elements {
            self.visit(element);
        }
    }

    pub fn sanitize(elements: &[Element]) -> Vec<Message> {
        let mut sanitizer = Self::new();
        sanitizer.render(elements);
        sanitizer.flush();
        sanitizer.messages
    }
}

static BASE64_HEADER_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^data:([\w/.+-]+);base64,").unwrap());
static INTERNAL_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^internal:sandbox/0/([0-9a-f]{64})$").unwrap());
static REQWEST_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

async fn sha256_file(path: &Path) -> io::Result<Output<Sha256>> {
    let mut file = File::open(path).await?;
    let mut buf = BytesMut::with_capacity(65536);
    let mut hash = Sha256::new();
    loop {
        buf.clear();
        let len = file.read(&mut buf).await?;
        if len == 0 {
            break;
        }
        hash.update(&buf[0..len]);
    }
    Ok(hash.finalize())
}

async fn store_file(file: &mut MessageFile) -> anyhow::Result<()> {
    if file.url.starts_with("data:") {
        let Some(header) = BASE64_HEADER_REGEX.captures(&file.url) else {
            bail!("Only Base64 data URI is supported.");
        };
        let data = BASE64_STANDARD.decode(&file.url[header.get_match().end()..])?;
        let sha256: String = Sha256::digest(&data).encode_hex();
        let mut to_path = PathBuf::new();
        to_path.push("files");
        to_path.push(&sha256);
        fs::write(to_path, &data).await?;
        file.url = format!("internal:sandbox/0/{sha256}");
    } else if file.url.starts_with("file:") {
        let from_path = Url::parse(&file.url)?
            .to_file_path()
            .map_err(|_| anyhow!("Invalid file URI."))?;
        let sha256: String = sha256_file(&from_path).await?.encode_hex();
        let mut to_path = PathBuf::new();
        to_path.push("files");
        to_path.push(&sha256);
        fs::copy(from_path, to_path).await?;
        file.url = format!("internal:sandbox/0/{sha256}");
    } else if file.url.starts_with("internal:") {
        let Some(link) = INTERNAL_REGEX.captures(&file.url) else {
            bail!("Invalid internal link: {}", file.url);
        };
        let mut path = PathBuf::new();
        path.push("files");
        path.push(link.get(1).unwrap().as_str());
        if !matches!(fs::try_exists(&path).await, Ok(true)) {
            bail!("File not exist: {}", path.display());
        }
    } else if file.url.starts_with("http:") || file.url.starts_with("https:") {
        let mut response = REQWEST_CLIENT.get(&file.url).send().await?;
        let mut tempfile = TempFile::builder().dir("files").create().await?;
        let mut hash = Sha256::new();
        while let Some(chunk) = response.chunk().await? {
            tempfile.write_all(&chunk).await?;
            hash.update(&chunk);
        }
        let sha256: String = hash.finalize().encode_hex();
        let from_path = tempfile.keep();
        let mut to_path = PathBuf::new();
        to_path.push("files");
        to_path.push(&sha256);
        fs::rename(from_path, to_path).await?;
        file.url = format!("internal:sandbox/0/{sha256}");
    } else {
        bail!("Invalid url: {}", file.url);
    }
    Ok(())
}

pub async fn store_files(messages: &mut [Message]) -> anyhow::Result<()> {
    for message in messages {
        for part in &mut message.parts {
            if let MessagePart::File(file) = part {
                store_file(file).await?
            }
        }
    }
    Ok(())
}

pub async fn insert_mention_names(
    guild_id: i64,
    conn: &mut SqliteConnection,
    messages: &mut [Message],
) -> anyhow::Result<()> {
    for message in messages {
        for part in &mut message.parts {
            match part {
                MessagePart::At(mention) => {
                    let user_id: i64 = mention.id.parse()?;
                    if user_id == 0 {
                        mention.name = "机器人".into();
                        continue;
                    }
                    let name = sqlx::query_scalar("SELECT name FROM members JOIN users ON user_id = users.id WHERE guild_id = ? AND user_id = ?")
                    .bind(guild_id)
                    .bind(user_id)
                    .fetch_optional(&mut *conn)
                    .await?;
                    let Some(name) = name else {
                        bail!("成员不存在");
                    };
                    mention.name = name;
                }
                MessagePart::Sharp(mention) => {
                    let channel_id: i64 = mention.id.parse()?;
                    let name = sqlx::query_scalar(
                        "SELECT name FROM channels WHERE guild_id = ? AND id = ?",
                    )
                    .bind(guild_id)
                    .bind(channel_id)
                    .fetch_optional(&mut *conn)
                    .await?;
                    let Some(name) = name else {
                        bail!("频道不存在");
                    };
                    mention.name = name;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

pub fn reject_mentions(messages: &[Message]) -> anyhow::Result<()> {
    for message in messages {
        for part in &message.parts {
            match part {
                MessagePart::At(_) => {
                    bail!("私聊中不能使用@")
                }
                MessagePart::Sharp(_) => {
                    bail!("私聊中不能使用#")
                }
                _ => {}
            }
        }
    }
    Ok(())
}

pub async fn insert_user_quote(
    conn: &mut SqliteConnection,
    user_id: i64,
    messages: &mut [Message],
) -> anyhow::Result<()> {
    let user_name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?;
    for message in messages {
        if let Some(quote) = &mut message.quote {
            let quote_id: i64 = quote.get_attr_str("id").unwrap().parse()?;
            let Some(row) = sqlx::query(
                "SELECT content, outgoing, deleted FROM user_messages WHERE id = ? AND user_id = ?",
            )
            .bind(quote_id)
            .bind(user_id)
            .fetch_optional(&mut *conn)
            .await?
            else {
                bail!("回复消息无效");
            };
            if row.get("deleted") {
                bail!("回复消息无效");
            }
            let content: String = row.get("content");
            let mut attrs = HashMap::new();
            let (sender_id, sender_name) = if row.get("outgoing") {
                (0, "机器人".into())
            } else {
                (user_id, user_name.clone())
            };
            attrs.insert("id".into(), AttrValue::Str(sender_id.to_string()));
            attrs.insert("name".into(), AttrValue::Str(sender_name));
            let author = Element {
                tag: "author".into(),
                attrs,
                children: Vec::new(),
            };
            let content: Vec<Element> = [author]
                .into_iter()
                .chain(parse(&content).into_iter().filter(|x| x.tag != "quote"))
                .collect();
            quote.children = content;
        }
    }
    Ok(())
}

pub async fn insert_channel_quote(
    conn: &mut SqliteConnection,
    channel_id: i64,
    messages: &mut [Message],
) -> anyhow::Result<()> {
    for message in messages {
        if let Some(quote) = &mut message.quote {
            let quote_id: i64 = quote.get_attr_str("id").unwrap().parse()?;
            let Some(row) =
                sqlx::query("SELECT content, user_id, deleted FROM channel_messages WHERE id = ? AND channel_id = ?")
                    .bind(quote_id)
                    .bind(channel_id)
                    .fetch_optional(&mut *conn)
                    .await?
            else {
                bail!("回复消息无效");
            };
            if row.get("deleted") {
                bail!("回复消息无效");
            }
            let content: String = row.get("content");
            let mut attrs = HashMap::new();
            let sender_id: Option<i64> = row.get("user_id");
            let (sender_id, sender_name) = if let Some(sender_id) = sender_id {
                let sender_name = sqlx::query_scalar("SELECT name FROM users WHERE id = ?")
                    .bind(sender_id)
                    .fetch_one(&mut *conn)
                    .await?;
                (sender_id, sender_name)
            } else {
                (0, "机器人".into())
            };
            attrs.insert("id".into(), AttrValue::Str(sender_id.to_string()));
            attrs.insert("name".into(), AttrValue::Str(sender_name));
            let author = Element {
                tag: "author".into(),
                attrs,
                children: Vec::new(),
            };
            let content: Vec<Element> = [author]
                .into_iter()
                .chain(parse(&content).into_iter().filter(|x| x.tag != "quote"))
                .collect();
            quote.children = content;
        }
    }
    Ok(())
}

pub fn render_messages(messages: &[Message]) -> Vec<String> {
    let mut rendered = Vec::new();
    for message in messages {
        let mut content = String::new();
        if let Some(quote) = &message.quote {
            content.push_str(&quote.to_string());
        }
        for part in &message.parts {
            match part {
                MessagePart::Text(text) => content.push_str(&dump(&text.content)),
                MessagePart::File(file) => {
                    let tag = match file.variant {
                        FileVariant::Image => "img",
                        FileVariant::Audio => "audio",
                        FileVariant::Video => "video",
                        FileVariant::File => "file",
                    }
                    .into();
                    let mut attrs = HashMap::new();
                    attrs.insert("src".into(), AttrValue::Str(file.url.clone()));
                    let element = Element {
                        tag,
                        attrs,
                        children: Vec::new(),
                    };
                    content.push_str(&element.to_string());
                }
                MessagePart::At(mention) => {
                    let mut attrs = HashMap::new();
                    attrs.insert("id".into(), AttrValue::Str(mention.id.clone()));
                    attrs.insert("name".into(), AttrValue::Str(mention.name.clone()));
                    let element = Element {
                        tag: "at".into(),
                        attrs,
                        children: Vec::new(),
                    };
                    content.push_str(&element.to_string());
                }
                MessagePart::Sharp(mention) => {
                    let mut attrs = HashMap::new();
                    attrs.insert("id".into(), AttrValue::Str(mention.id.clone()));
                    attrs.insert("name".into(), AttrValue::Str(mention.name.clone()));
                    let element = Element {
                        tag: "sharp".into(),
                        attrs,
                        children: Vec::new(),
                    };
                    content.push_str(&element.to_string());
                }
            }
        }
        rendered.push(content);
    }
    rendered
}
