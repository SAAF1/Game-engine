//! What the main thread and the render thread did in the slowest pictures, beside what they do in a normal one.

use super::share;
use crate::stats::{JOBS, MainThread, RENDER_STAGES, RenderThread, STAGES};

/// So many of the slowest are listed.
const LISTED: usize = 10;
/// Parts that took this many milliseconds more than normally are named.
const WORTH_NAMING: f32 = 3.0;

const PARTS: usize = STAGES.len() + JOBS.len() + RENDER_STAGES.len();

/// In milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Picture {
    whole: f32,
    /// Seconds since the measurement began.
    at: f32,
    main: f32,
    parts: [f32; PARTS],
}

impl Picture {
    /// Of the picture before the one being worked out. The render thread may still be busy with it, so
    /// [`describe`] also looks at what it says one picture later.
    pub fn new(whole: f32, at: f32, main: &MainThread, render: &RenderThread) -> Self {
        let mut parts = [0.0; PARTS];
        let all = main.parts.into_iter().chain(render.parts());
        parts.iter_mut().zip(all).for_each(|(part, time)| *part = time);
        Self { whole, at, main: main.whole, parts }
    }
}

fn name(part: usize) -> String {
    let main = STAGES.len() + JOBS.len();
    match part {
        _ if part < STAGES.len() => format!("main thread, {}", STAGES[part]),
        _ if part < main => JOBS[part - STAGES.len()].into(),
        _ => format!("render thread, {}", RENDER_STAGES[part - main]),
    }
}

pub(super) fn describe(pictures: &[Picture]) -> String {
    if pictures.is_empty() {
        return String::new();
    }
    let middle = |of: &dyn Fn(&Picture) -> f32| {
        let mut times: Vec<_> = pictures.iter().map(of).collect();
        times.sort_by(f32::total_cmp);
        share(&times, 0.5)
    };
    let normal: Vec<_> = (0..PARTS).map(|part| middle(&|picture| picture.parts[part])).collect();
    let mut order: Vec<_> = (0..pictures.len()).collect();
    order.sort_by(|&a, &b| pictures[b].whole.total_cmp(&pictures[a].whole));
    let mut text = format!(
        "slowest pictures. The middle one takes {:.1} ms, of which the main thread works {:.1}. More than normal, in ms:\n",
        middle(&|picture| picture.whole),
        middle(&|picture| picture.main),
    );
    for &number in order.iter().take(LISTED) {
        let Picture { whole, at, main, parts } = &pictures[number];
        let next = &pictures.get(number + 1).unwrap_or(&pictures[number]).parts;
        let mut more: Vec<_> = (0..PARTS)
            .map(|part| (part, parts[part].max(next[part]) - normal[part]))
            .filter(|(_, more)| *more >= WORTH_NAMING)
            .collect();
        more.sort_by(|a, b| b.1.total_cmp(&a.1));
        let more: Vec<_> = more.into_iter().map(|(part, more)| format!("{} +{more:.0}", name(part))).collect();
        let more = if more.is_empty() { "nothing that is timed".into() } else { more.join("; ") };
        text += &format!("  {whole:.0} ms at {at:.1} s, main thread {main:.0}: {more}\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_picture_names_what_took_longer() {
        let normal = Picture { whole: 17.0, at: 0.0, main: 5.0, parts: [1.0; PARTS] };
        let mut pictures = vec![normal.clone(); 20];
        pictures[7] = Picture { whole: 90.0, at: 3.0, main: 80.0, ..normal };
        pictures[7].parts[STAGES.len()] = 71.0;
        *pictures[8].parts.last_mut().unwrap() = 11.0;
        let text = describe(&pictures);
        let (job, stage) = (JOBS[0], RENDER_STAGES.last().unwrap());
        let line = format!("90 ms at 3.0 s, main thread 80: {job} +70; render thread, {stage} +10\n");
        assert!(text.contains(&line), "{text}");
        assert!(describe(&[]).is_empty());
    }
}
