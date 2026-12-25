//! Work done on a copy of the song, put on the song later (the design page's `agent`: a
//! job). The song may have gone on meanwhile: only what the work changed is changed, and
//! where the song changed the same thing since, the work is refused rather than merged.

use super::alone::{Kind, Seg, current, diff, payload, rebuilt, set_at};
use super::{Session, Txn};
use crate::Error;
use moody_model::{ConversationId, Op, Project, Target};
use serde_json::Value;

/// What was done on a fork, against the song it began on.
#[derive(Clone, Debug)]
pub struct Work {
    base: Project,
    /// Where its conversations were.
    on: Vec<(ConversationId, Target)>,
    ops: Vec<Op>,
    /// The conversations it moved: from where, and to where.
    moved: Vec<(ConversationId, Target, Target)>,
}

impl Work {
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// The song it began on.
    pub fn base(&self) -> &Project {
        &self.base
    }
}

/// Why `put_in` refuses what no longer fits.
const CHANGED: &str = "the song has changed there since";

fn changed() -> Error {
    Error::Refused(CHANGED.into())
}

fn value_at<'a>(value: &'a Value, path: &[Seg]) -> Option<&'a Value> {
    let Some((first, rest)) = path.split_first() else { return Some(value) };
    match first {
        // A field written only when set is absent when it is not.
        Seg::Field(k) => value.as_object().map(|o| o.get(k).unwrap_or(&Value::Null)),
        Seg::Id(id) => value.as_array().and_then(|a| a.iter().find(|e| e.get("id") == Some(id))),
    }
    .and_then(|next| value_at(next, rest))
}

/// What `op` takes out, as it is in `project`.
fn taken(op: &Op, project: &Project) -> Option<Value> {
    let json = match op {
        Op::RemoveItem(id) => serde_json::to_value(project.item(*id)?.item),
        Op::RemoveTrack(id) => serde_json::to_value(project.track(*id)?),
        Op::RemoveLane(id) => serde_json::to_value(project.lane(*id)?.1),
        _ => return None,
    };
    json.ok()
}

/// Does on the song what `op` did on the copy, which is `there` just before it.
fn redo(t: &mut Txn, op: &Op, there: &Project) -> Result<(), Error> {
    if payload(op).1 == Kind::Whole {
        if taken(op, there) != taken(op, t.project()) {
            return Err(changed());
        }
        return t.apply(op.clone()).map_err(|_| changed());
    }
    let (Some(was), Some(mut value)) = (current(op, there), current(op, t.project())) else {
        // A lane's place: it has no value of its own to compare.
        return match op {
            Op::MoveLane { .. } => t.apply(op.clone()).map_err(|_| changed()),
            _ => Err(changed()),
        };
    };
    let mut leaves = Vec::new();
    diff(&mut Vec::new(), &was, &payload(op).2, &mut leaves);
    let mut any = false;
    for (path, before, after) in leaves {
        // Arming follows the selection, on the copy too (`set_armed`): it is no work.
        if path.last() == Some(&Seg::Field("armed".into())) {
            continue;
        }
        let now = value_at(&value, &path).ok_or_else(changed)?;
        if *now == after {
            continue;
        }
        if *now != before || !set_at(&mut value, &path, after) {
            return Err(changed());
        }
        any = true;
    }
    if any {
        let op = rebuilt(op, value).map_err(|e| Error::Refused(format!("it cannot be put on the song: {e}")))?;
        t.apply(op).map_err(|_| changed())?;
    }
    Ok(())
}

impl Session {
    /// A copy of the song to work on, and what will have been done on it: nothing yet.
    pub fn begin_work(&self) -> (Session, Work) {
        let on = self.comments.conversations().iter().map(|c| (c.id, c.on.clone())).collect();
        (self.fork(), Work { base: self.project.clone(), on, ops: Vec::new(), moved: Vec::new() })
    }

    /// On such a copy: adds what was done on it since last asked.
    pub fn add_work(&mut self, work: &mut Work) {
        self.commit_preview();
        work.ops.extend(self.take_changes().into_iter().flat_map(|c| c.ops));
        let moved = work.on.iter().filter_map(|(id, was)| {
            let now = &self.comments.conversation(*id)?.on;
            (now != was).then(|| (*id, was.clone(), now.clone()))
        });
        work.moved = moved.collect();
    }

    /// Puts work done on a fork on this song, as one undo step called `title`. Refused,
    /// with nothing done, when the song has changed since where the work changed it, or
    /// when what it was on is gone.
    pub fn put_in(&mut self, title: &str, work: &Work) -> Result<(), Error> {
        let depth = self.newest_step();
        self.edit(title, |t| {
            let mut there = work.base.clone();
            for op in &work.ops {
                redo(t, op, &there)?;
                op.clone().apply(&mut there).map_err(|_| changed())?;
            }
            Ok(())
        })?;
        if self.newest_step() == depth {
            return Err(Error::Refused("the song is like that already".into()));
        }
        let still = |(id, from, to): &(ConversationId, Target, Target)| {
            self.comments.conversation(*id).filter(|c| c.on == *from).map(|_| (*id, to.clone()))
        };
        let moves = work.moved.iter().filter_map(still).collect();
        let back = self.move_comments(moves);
        if let Some(step) = self.undo.last_mut() {
            step.comments.extend(back);
        }
        Ok(())
    }

    /// The song as it would be with `work` on it; this session is left as it is.
    pub fn with_work(&self, work: &Work) -> Result<Project, Error> {
        let mut fork = self.fork();
        fork.put_in("", work)?;
        Ok(fork.project)
    }
}
