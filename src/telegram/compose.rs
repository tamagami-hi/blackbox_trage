use std::collections::VecDeque;

pub(crate) const MAX_MESSAGE_CHARS: usize = 4096;
const SEPARATOR: &str = "\n\n";
const PART_MARK_ROOM: usize = 16;

pub(crate) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

pub(crate) fn fits_with(batch: &str, next: &str) -> bool {
    length(batch) + length(SEPARATOR) + length(next) <= MAX_MESSAGE_CHARS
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

pub(crate) fn parts(text: &str) -> Vec<String> {
    if length(text) <= MAX_MESSAGE_CHARS {
        return vec![text.to_owned()];
    }
    let budget = MAX_MESSAGE_CHARS - PART_MARK_ROOM;
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in text.split_inclusive('\n') {
        for chunk in cut(line, budget) {
            if !current.is_empty() && length(&current) + length(&chunk) > budget {
                pieces.push(std::mem::take(&mut current));
            }
            current.push_str(&chunk);
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    let total = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(at, piece)| format!("({} of {total})\n{}", at + 1, piece.trim_end()))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/telegram/compose.rs"]
mod tests;
