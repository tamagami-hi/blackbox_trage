use std::collections::VecDeque;

use super::html::{escape, plain};

pub(crate) const MAX_MESSAGE_CHARS: usize = 4094;
const SEPARATOR: &str = "\n\n";
const PART_MARK_ROOM: usize = 16;

pub(crate) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

pub(crate) fn visible(html: &str) -> usize {
    length(&plain(html))
}

pub(crate) fn fits_with(batch: &str, next: &str) -> bool {
    visible(batch) + length(SEPARATOR) + visible(next) <= MAX_MESSAGE_CHARS
}

pub(crate) fn join(batch: &mut String, next: &str) {
    batch.push_str(SEPARATOR);
    batch.push_str(next);
}

pub(crate) fn coalesce(queue: &mut VecDeque<String>) -> Option<String> {
    let mut batch = queue.pop_front()?;
    while let Some(next) = queue.front() {
        if !fits_with(&batch, next) {
            break;
        }
        join(&mut batch, next);
        queue.pop_front();
    }
    Some(batch)
}

fn segments(html: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut depth: usize = 0;
    let mut tag: Option<String> = None;
    for character in html.chars() {
        match (&mut tag, character) {
            (None, '\n') if depth == 0 => {
                segments.push(std::mem::take(&mut current));
                continue;
            }
            (None, '<') => tag = Some(String::new()),
            (Some(name), '>') => {
                if name.starts_with('/') {
                    depth = depth.saturating_sub(1);
                } else {
                    depth += 1;
                }
                tag = None;
            }
            (Some(name), other) => name.push(other),
            (None, _) => {}
        }
        current.push(character);
    }
    segments.push(current);
    segments
}

fn cut(line: &str, budget: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut used = 0;
    for character in line.chars() {
        let width = character.len_utf16();
        if used + width > budget {
            chunks.push(std::mem::take(&mut current));
            used = 0;
        }
        current.push(character);
        used += width;
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

pub(crate) fn parts(html: &str) -> Vec<String> {
    if visible(html) <= MAX_MESSAGE_CHARS {
        return vec![html.to_owned()];
    }
    let budget = MAX_MESSAGE_CHARS - PART_MARK_ROOM;
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut used = 0;
    for segment in segments(html) {
        let shown = visible(&segment);
        let chunks = if shown > budget {
            cut(&plain(&segment), budget)
                .iter()
                .map(|chunk| (escape(chunk), length(chunk)))
                .collect()
        } else {
            vec![(segment, shown)]
        };
        for (chunk, shown) in chunks {
            if !current.is_empty() && used + 1 + shown > budget {
                pieces.push(std::mem::take(&mut current));
                used = 0;
            }
            if !current.is_empty() {
                current.push('\n');
                used += 1;
            }
            current.push_str(&chunk);
            used += shown;
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    let total = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(at, piece)| format!("<i>({} of {total})</i>\n{piece}", at + 1))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/telegram/compose.rs"]
mod tests;
